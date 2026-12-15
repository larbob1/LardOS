# LardOS — UI design checkpoint

Date: 2026-12-14
Branch: `dev` (original checkpoint branch: `Dev0.0.01`)
Status: corrected Revision 7 retained as the owner-approved frozen visual baseline; not a functional application.

## Saved baseline

- Preview: [LardOS-Dev0.0.01.html](LardOS-Dev0.0.01.html)
- Revision 7 UI commit: `2cfb1a0c236f826d094b2f256126e8f7210a37f7`
- Revision 7 documented baseline commit: `adae35d62b8bab58e71612fe57ec1493f84f0eda`
- HTML blob: `40b34ae445e4e3a95f78e31f1debb329533c6289`
- [Immutable baseline](https://github.com/larbob1/LardOS/tree/adae35d62b8bab58e71612fe57ec1493f84f0eda)

- Current corrected source commit: `0684404a47d960fff2a3b18a6a3c30484759f930`
- Current HTML blob: `994767a979f15888c5eaa1e187d5d9230eaf6c76`
- Exact corrected archive: `version/ui/Dev0.0.01/Revision-7-logo-correction.html`
- The hashes above for original Revision 7 remain historical identifiers. The correction removed only the redundant workspace project-header logo.

## Owner direction

- Research, planning and UI mockups only. Functional application development remains unauthorized until the plan is finalized and explicitly approved.
- The owner must explicitly approve any proposed change before implementation, including UI, research documents, architecture, repository organization, settings and functionality. Independent read-only research, audits and suggestions are encouraged. Implement only the approved scope; disclose any limitations or necessary deviations and obtain approval before expanding scope.
- Preserve Revision 7 for now. Settings layout is especially close to the desired design.
- Keep the interface simple, with deep blacks and grays, off-white primary actions and deep green, orange and red status colors. Retain the current core panel layout.
- The existing top-left LardOS logo returns to the Dashboard in one click, including expanded chat. Retain the red Stop All control.
- Projects uses square repository tiles, top-of-page Sync GitHub and New project controls, and no redundant Other repositories tile.
- Workspace: permanently visible progress on the left, chat in the center, approvals/blockers above tasks/activity on the right. No separate GitHub panel or collapsible sections; Expand Chat is retained.
- Use "Place holder" for illustrative dynamic content; remove preview-specific explanatory copy. No invented progress. The seven progress rows are illustrative, not fixed task categories; actual progress should derive from the active project's plan.
- User-facing scrollbars only in the Projects grid when needed and in the chat conversation when needed. Chat header and composer remain stationary. Other regions must not silently hide essential data.
- Preserve the nine-category Settings sidebar and content arrangement.

## Read-only audit findings

Static inspection and JavaScript execution against a simulated document environment returned 17/17 passing checks (startup, routes, nine Settings categories, focus-mode state and Escape behavior, Dashboard navigation, invalid-route fallbacks). Exactly two explicit vertical auto-overflow regions were identified in CSS. Primary and secondary text contrast against the panel is approximately 15.45:1 and 6.85:1; primary action text 13.52:1; Stop All text 5.32:1. No external scripts were found.

These checks do not constitute live browser, visual, hardware, accessibility or production functionality validation. No real AI, GitHub connection, operational controls or live data are implemented. Potential clipping and information capacity in non-scrolling panels remain unresolved. The written research UI specification has now been synchronized with the owner-approved visual baseline. Prior audit results remain historical, not a new browser test.

## Unapproved proposals (review only)

| ID | Proposal | Priority |
| --- | --- | --- |
| UI-01 | Design access to detailed project progress without additional scrolling. | High |
| UI-02 | Design an approval-request detail window. | High |
| UI-03 | Design bounded task/activity summaries for large workloads. | High |
| UI-04 | Design viewing versus activating projects and status indicators. | Medium |
| UI-05 | Design chat messages and attachments. | Medium |
| UI-06 | Establish minimum supported window dimensions and avoid clipping. | Medium |
| UI-07 | Validate keyboard navigation and accessibility in a real browser. | Medium |
| UI-08 | Synchronize written UI specification with current owner direction. Completed as documentation only. | Complete |
| UI-09 | Propose removing obsolete CSS without visual changes. | Low |

Except the completed documentation-only UI-08 synchronization, no proposal in this table is approved for implementation by this checkpoint. Suggested display validation: 1920×1080 primary; 2560×1440, 3840×2160, 1600×900, 1366×768 and 1280×720 as additional cases.

## Resume instruction

Read this checkpoint, the saved preview, and research documents before continuing. Treat unresolved proposals as questions for the owner, not a task execution queue. Do not change the UI or begin functionality without explicit approval. The checkpoint records the current state; the HTML preview remains byte-identical.
