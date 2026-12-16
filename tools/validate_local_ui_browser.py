"""Optional live browser smoke test. Requires installed Firefox and a local Ollama model."""
import json, os, pathlib, re, shutil, socket, subprocess, tempfile, time
root = pathlib.Path(__file__).resolve().parents[1]
firefox = shutil.which("firefox")
if not firefox: raise SystemExit("Firefox is required")
if not (root / "target/debug/lardos-controller").exists(): raise SystemExit("Build the controller first")
server = subprocess.Popen([str(root/'target/debug/lardos-controller'), '--serve-local-ui'], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
browser = None
try:
    line = server.stdout.readline().strip()
    url = re.search(r'http://\S+', line).group()
    print('UI:', url)
    with tempfile.TemporaryDirectory(dir=root / "target") as profile:
        port_socket = socket.socket()
        port_socket.bind(('127.0.0.1', 0))
        port = port_socket.getsockname()[1]
        port_socket.close()
        pathlib.Path(profile, 'user.js').write_text('\n'.join([
          f'user_pref("marionette.port", {port});',
          'user_pref("app.update.enabled", false);',
          'user_pref("datareporting.healthreport.uploadEnabled", false);',
          'user_pref("toolkit.telemetry.enabled", false);',
          'user_pref("browser.shell.checkDefaultBrowser", false);',
          'user_pref("network.captive-portal-service.enabled", false);',
          'user_pref("network.connectivity-service.enabled", false);',
          'user_pref("browser.startup.homepage_override.mstone", "ignore");',
          'user_pref("browser.startup.page", 0);',
          'user_pref("app.normandy.enabled", false);',
        ]))
        browser = subprocess.Popen([firefox, '--headless', '--no-remote', '--profile', profile, '--marionette', 'about:blank'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env={**os.environ, 'MOZ_HEADLESS':'1'})
        deadline = time.monotonic() + 20
        while True:
            try:
                sock = socket.create_connection(('127.0.0.1', port), timeout=2)
                break
            except OSError:
                if time.monotonic() > deadline: raise RuntimeError('Firefox Marionette did not start')
                time.sleep(.2)
        sock.settimeout(200)
        def receive():
            digits = b''
            while True:
                b = sock.recv(1)
                if b == b':': break
                if not b: raise RuntimeError('connection closed')
                digits += b
            size = int(digits)
            data = b''
            while len(data) < size:
                chunk = sock.recv(size-len(data))
                if not chunk: raise RuntimeError('connection closed')
                data += chunk
            return json.loads(data)
        print('Browser protocol:', receive().get('marionetteProtocol'))
        counter = 0
        def command(name, params):
            global counter
            counter += 1
            body = json.dumps([0, counter, name, params]).encode()
            sock.sendall(str(len(body)).encode()+b':'+body)
            response = receive()
            if response[2]: raise RuntimeError(response[2])
            return response[3]
        command('WebDriver:NewSession', {})
        command('WebDriver:Navigate', {'url':url})
        def execute(script):
            return command('WebDriver:ExecuteScript', {'script':script, 'args':[], 'newSandbox':False}).get('value')
        for _ in range(50):
            state = execute("return [document.querySelector('.chat-main') !== null, document.querySelector('select[aria-label=\"Local model\"]')?.options.length, document.querySelector('.compose textarea')?.disabled, document.querySelector('.global-stop').disabled]")
            if state and state[1]: break
            time.sleep(.2)
        print('Initial UI:', state, execute("return document.querySelector('.chat-main').innerText"))
        assert state[0] and state[1] and not state[2] and not state[3], state
        execute("document.querySelector('.compose textarea').value='Reply with exactly READY'; document.querySelector('.compose .primary').click(); return true")
        deadline = time.monotonic()+190
        while time.monotonic()<deadline:
            state = execute("return [document.querySelector('.chat-main').innerText, document.querySelector('.compose .primary').disabled]")
            if not state[1]: break
            time.sleep(1)
        print('Chat:', state[0][:500])
        assert 'Local AI' in state[0] and 'READY' in state[0], state
        execute("document.querySelector('.global-stop').click(); return true")
        time.sleep(.3)
        state = execute("return [document.querySelector('.chat-main').innerText, document.querySelector('.compose textarea').disabled]")
        print('Stopped:', state[1])
        assert state[1] and 'Stopped' in state[0], state
        command('WebDriver:DeleteSession', {})
        sock.close()
        browser.terminate()
        browser.wait(timeout=10)
        browser = None
finally:
    if browser:
        browser.kill()
        browser.wait()
    server.terminate()
    server.wait()
    print("Server errors:", server.stderr.read()[:2000])
