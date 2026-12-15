# LardOS — UI specification
2026-12-14. Written requirements take precedence over conceptual image artifacts.

## Design system
Maximized responsive desktop layout; near-black background, charcoal surfaces, light-gray text and controls, subtle borders, generous spacing. Green = healthy/working, yellow = waiting/attention, red = failed/stopped and emergency Stop All. Idle is gray. No decorative gradients, neon, colored navigation or unrelated statistics. Avoid redundant buttons and shortcuts. Primary navigation: Dashboard, Projects, Settings. Always accessible red Stop All. Agent tools and details are contextual, not a separate primary tab.

## Dashboard (startup)
One active project card with repository name, current status, overall evidence-based completion bar, Open Chat and Open Project. Small actionable approvals and blockers list below; empty states when none. Dashboard-only approvals, blockers and milestone updates; no desktop notifications. Work continues on unblocked tasks, and pending merge evidence stays current. Do not show every diagnostic or fake progress. Local lead updates summaries through internal tools; actual metrics and approval states are sourced from controller.

## Projects
File-explorer-style square GitHub repository tiles in a responsive grid, not a list. Compact name/status/progress diagnostics. Automatically list and sync accessible repositories; inactive repositories are read-only. New Project and GitHub connection/sync controls. Only one project can work at a time. Opening inactive project for inspection is distinct from activating it; switching checkpoints/pauses previous project. LardOS preconfigured as a dedicated self-development project.

## Project workspace
Full-size workspace with independently collapsible/expandable sections for progress, tasks, AI agents, tests, GitHub history/branches, activity, approvals and blockers; all can be open simultaneously if desired. Keep overview clean by default. Project-level pause/resume/stop and individual worker controls. No separate Agents top-level tab. Optional navigation to GitHub. No fabricated ETA or percentages.

## Project chat
Separate, maximizable ChatGPT-like window with generous conversation width, minimal header/composer, local lead identity, attachments and send. One persistent conversation per project; cloud worker conversations optional inspection, not required for owner interaction. Chat history stored locally and isolated by project. Stop All remains accessible.

## Settings
For the first functional milestone, prioritize a minimal dashboard, local-lead chat, project selection, approval/blocker queue and emergency Stop All. Show cloud-ready, limited-maintenance and stopped/blocked states truthfully; identify deferred cloud-dependent work and availability blockers without claiming guaranteed access. Defer nonessential visual polish until the secure self-development loop is validated.

Provisional implementation: native Rust interface using Iced as the leading candidate, with egui evaluated against the same dashboard, rich chat, accessibility and gaming-mode requirements. The isolated browser opens only when needed and is not the dashboard renderer. No prototype measurements yet.

Clean grouped categories: GitHub, Local AI, cloud providers, system/resources, interface, security/permissions, storage and updates. Zero additional spending, configurable dedicated-drive reserve (minimum 2 GB plus job headroom), one-active-project policy and approval gates clearly communicated; agents cannot disable invariants. Actual limits and hardware values to be benchmarked. Manual approval to install the exact validated LardOS update; show stage, verification evidence, storage/compatibility blockers, last-known-good version and recovery status. Automatic rollback on failure, with compatible data restoration. Provide clean shutdown guidance before safe drive removal; no host startup registration. Gaming Mode settings and lightweight tray pause/resume. Approvals show reasons, evidence and alternatives with pros/cons, and identify the exact tested revision where applicable. Configurable permission requests use the same dashboard queue and show current/requested scope, benefits and risks, with explicit approve/reject controls. Core restrictions are not toggleable; denied or unanswered requests leave existing permissions unchanged. Display recovery and workspace dependency blockers without prompting for host changes. Cloud provider settings show individual enable/disable controls, supported interaction modes, connection state, available allowance where reported, and verification blockers. Disabled or unverified connectors cannot be activated by a toggle alone. New connector modules require owner approval and validation; built-in browser remains separate from personal browser sessions.

## Reference images
Latest full-size concepts: dashboard, project grid/workspace (two variants), settings; earlier concepts show chat and design evolution. Images have illustrative statuses and may contain outdated sidebars, oversized cards, bright bars, redundant navigation or toggle controls inconsistent with this spec. These are not implementation screenshots. Original PNG assets are not yet uploaded to this branch; use the separately exported mockup archive. Do not treat fictional metrics as real.

Public-safe repository and data-handling requirements: see [public-safety.md](public-safety.md).
