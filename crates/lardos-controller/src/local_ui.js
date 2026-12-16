(() => {
  const token = "__SESSION_TOKEN__";
  const chat = document.querySelector(".chat-main");
  const composer = document.querySelector(".composer");
  const input = composer.querySelector("textarea");
  const send = composer.querySelector(".primary");
  const status = document.querySelector(".chat-status");
  const select = document.createElement("select");
  select.setAttribute("aria-label", "Local model");
  select.style.cssText = "max-width:155px;background:#1b1e21;color:#e3e5e7;border:1px solid #41464c;border-radius:6px;padding:6px";
  status.replaceWith(select);
  let stopped = false;
  let busy = false;
  const stop = document.querySelector(".global-stop");
  const workspaceStop = [...document.querySelectorAll(".project-top .actions button")].find(el => el.textContent.trim() === "Stop");
  async function api(path, body = "") {
    const response = await fetch(path, {
      method: "POST", headers: {"X-LardOS-Session": token, "Content-Type": "text/plain"}, body
    });
    if (!response.ok) throw new Error(await response.text());
    return response;
  }
  function message(label, text) {
    if (!chat.dataset.started) {
      chat.replaceChildren();
      chat.dataset.started = "true";
    }
    const item = document.createElement("section");
    item.style.cssText = "text-align:left;padding:12px 0;border-bottom:1px solid #30363b;overflow-wrap:anywhere";
    const heading = document.createElement("strong");
    heading.textContent = label;
    const content = document.createElement("p");
    content.style.whiteSpace = "pre-wrap";
    content.textContent = text;
    item.append(heading, content);
    chat.append(item);
    chat.scrollTop = chat.scrollHeight;
  }
  function update() {
    input.disabled = stopped || busy || !select.value;
    send.disabled = input.disabled;
    select.disabled = stopped || busy || !select.options.length;
  }
  async function models() {
    try {
      const rows = await (await api("/api/models")).json();
      select.replaceChildren();
      for (const row of rows) {
        const option = document.createElement("option");
        option.value = row.name + "\n" + row.digest;
        option.textContent = row.name;
        select.append(option);
      }
      if (!rows.length) {
        const option = document.createElement("option");
        option.value = "";
        option.textContent = "No local models";
        select.append(option);
        message("LardOS", "No installed local GGUF models were found.");
      }
    } catch (error) {
      message("Local model unavailable", error.message);
    }
    update();
  }
  async function submit() {
    const prompt = input.value.trim();
    if (!prompt || stopped || busy || !select.value) return;
    if (new TextEncoder().encode(prompt).length > 16384) {
      message("LardOS", "Prompt exceeds the 16 KiB limit.");
      return;
    }
    busy = true;
    update();
    input.value = "";
    message("You", prompt);
    try {
      const response = await (await api("/api/generate", select.value + "\n" + prompt)).text();
      if (!stopped) message("Local AI", response);
    } catch (error) {
      if (!stopped) message("LardOS", error.message);
    } finally {
      busy = false;
      update();
    }
  }
  async function halt() {
    stopped = true;
    update();
    try {
      await api("/api/stop");
      message("LardOS", "Stopped. Restart the graphical prototype to continue.");
    } catch (error) {
      message("Stop could not be confirmed", error.message + ". Close the controller process.");
    }
  }
  send.addEventListener("click", submit);
  input.addEventListener("keydown", event => {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      submit();
    }
  });
  stop.disabled = false;
  stop.addEventListener("click", halt);
  if (workspaceStop) {
    workspaceStop.disabled = false;
    workspaceStop.addEventListener("click", halt);
  }
  update();
  models();
})();
