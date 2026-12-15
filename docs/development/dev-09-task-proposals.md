# DEV-09 — Inert task proposal interface

The isolated synthetic candidate now accepts manually supplied structured task proposals containing a bounded title, acceptance description, and priority. No model execution, provider integration, external tools, commands, or background loop exists.

The central controller retains one pending immutable proposal snapshot, tied to the selected project, fixture session correlation value, monotonic proposal ID and 60-second expiry. Only the synthetic lead may submit a proposal for the active project. The synthetic owner may inspect, reject or approve the exact pending snapshot. Approval inserts a task record; it is not execution permission. Rejection, expiry, project switching, stop, restart and lockdown invalidate pending proposals. The task review and stop gates remain in place. Proposal state and decisions are in memory only; durable decision history, authenticated identities and real model interfaces remain pending.

The native demonstration was updated to exercise wrong role/project, no task insertion before approval, rejection, one-use approval, project switching and stop. These scenarios have been authored but not run. The execution environment was checked and no cargo, rustc or rustfmt executable was found. No SQL schema changed and no new SQLite execution or Rust test pass is claimed. The candidate remains isolated from the active workspace with unresolved dependency validation.

No live provider, autonomous workflow, external effect, UI change, spending or promotion to tested.
