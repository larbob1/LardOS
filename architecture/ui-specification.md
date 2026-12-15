# LardOS — UI specification
2026-12-14 baseline, synchronized with latest owner decisions. Corrected Revision 7 HTML is the authoritative visual reference; older concepts are historical. This is a UI-only design, not functional implementation.

## Design system
Maximized responsive desktop layout; near-black background, charcoal surfaces, light-gray text and controls, subtle borders, generous spacing. Deep green = healthy/working, deep orange = waiting/attention, deep red = failed/stopped and emergency Stop All. Idle is gray. No decorative gradients, neon, colored navigation or unrelated statistics. Avoid redundant buttons and shortcuts. Primary navigation: Dashboard, Projects, Settings. The top-left logo returns directly to Dashboard, including during expanded chat. Always accessible red Stop All. Agent tools and details are contextual, not a separate primary tab.

## Dashboard (startup)
One active project card with repository name, current status, overall evidence-based completion bar, Open Project. Actionable approvals and blockers panel below, also surfaced in the workspace; empty states when none. No desktop notifications. Work continues on unblocked tasks, and pending merge evidence stays current. Do not show every diagnostic or fake progress. Local lead updates summaries through internal tools; actual metrics and approval states are sourced from controller.

## Projects
File-explorer-style square GitHub repository tiles in a responsive grid, not a list. Compact name/status/progress diagnostics. Automatically list and sync accessible repositories; inactive repositories are read-only. Top-of-page Sync GitHub and New project controls; no redundant Other repositories tile. Only one project can work at a time. Opening inactive project for inspection is distinct from activating it; switching checkpoints/pauses previous project. LardOS preconfigured as a dedicated self-development project.

## Project workspace
Full-size permanently visible three-column workspace: project progress and dynamic development objectives on the left; persistent chat with Expand Chat in the center; Approvals & blockers above Tasks & activity on the right. Keep the approved core arrangement. No collapsible sections, separate GitHub panel or separate Agents tab. Project pause/stop controls remain; resume behavior and contextual worker controls require design review. No fabricated ETA or percentages.

## Project chat
Integrated central chat with Expand Chat, stationary header/composer, local lead identity, attachments and send. One persistent conversation per project; cloud worker conversations optional inspection, not required for owner interaction. Chat history stored locally and isolated by project. Stop All remains accessible.

## Settings
For the first functional milestone, prioritize a minimal dashboard, local-lead chat, project selection, approval/blocker queue and emergency Stop All. Show cloud-ready, limited-maintenance and stopped/blocked states truthfully; identify deferred cloud-dependent work and availability blockers without claiming guaranteed access. Defer nonessential visual polish until the secure self-development loop is validated.

Provisional implementation: native Rust interface using Iced as the leading candidate, with egui evaluated against the same dashboard, rich chat, accessibility and gaming-mode requirements. The isolated browser opens only when needed and is not the dashboard renderer. No prototype measurements yet.

Preserve the approved nine-category sidebar and content arrangement: General, GitHub, Local AI, Cloud providers, System & gaming, Interface, Security & permissions, Storage & memory, Updates. Zero additional spending, configurable dedicated-drive reserve (minimum 2 GB plus job headroom), one-active-project policy and approval gates clearly communicated; agents cannot disable invariants. Actual limits and hardware values to be benchmarked. Manual approval to install the exact validated LardOS update; show stage, verification evidence, storage/compatibility blockers, last-known-good version and recovery status. Automatic rollback on failure, with compatible data restoration. Provide clean shutdown guidance before safe drive removal; no host startup registration. Gaming Mode settings and lightweight tray pause/resume. Approvals show reasons, evidence and alternatives with pros/cons, and identify the exact tested revision where applicable. Configurable permission requests and mature feature proposals use the existing Dashboard/workspace Approvals & blockers system and show current/requested scope, benefits and risks, with explicit approve/reject controls. Core restrictions are not toggleable; denied or unanswered requests leave existing permissions unchanged. Display recovery and workspace dependency blockers without prompting for host changes. Cloud provider settings show individual enable/disable controls, supported interaction modes, connection state, available allowance where reported, and verification blockers. Disabled or unverified connectors cannot be activated by a toggle alone. New connector modules require owner approval and validation; built-in browser remains separate from personal browser sessions.

## Reference images
Current visual reference: `dev/ui-preview/LardOS-Dev0.0.01.html`, corrected Revision 7 (source commit `0684404a47d960fff2a3b18a6a3c30484759f930`). Exact corrected archive: `version/ui/Dev0.0.01/Revision-7-logo-correction.html`. Earlier concepts and all seven historical revisions remain historical; no fictional metrics as real.

Public-safe repository and data-handling requirements: see [public-safety.md](../security/public-safety.md).

## Scrolling and placeholders
User-facing scrollbars only in Projects grid and chat conversation. Chat header and composer remain stationary. Other regions must not silently hide essential information; bounded summaries, pagination or contextual detail interactions require research and owner approval. Use `Place holder` for mock dynamic content; seven progress rows are illustrative, not fixed categories. No visual changes without explicit owner approval.
