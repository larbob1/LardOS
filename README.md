# LardOS — feature proposals

This branch is the permanent home for potential, unapproved scope expansions. It is not an implementation branch. Both owner and AI may originate ideas. Current Phase 0 changes always require explicit owner approval; future application autonomy does not grant the present assistant authority.

## Lifecycle

- ideas/: recorded ideas, not yet investigated.
- investigating/: research in progress.
- pending-approval/: sufficiently researched proposals awaiting owner decision.
- approved/: exact approved proposal and decision record; transfer only authorized planning into research and implementation into dev under the applicable authorization.
- deferred/: owner-deferred proposals, with reason and conditions for reconsideration.
- denied/: owner-denied or documented unsuitable ideas; retain reasoning to prevent repeated investigation. AI recommendations to reject are not owner decisions.

Use a stable proposal ID and one canonical proposal record; preserve history when moving between states. Update the index with state, disposition and evidence links. No approval by silence; no implementation based solely on proposal existence. Approved scope does not grant separate permission for credentials, connectors, spending, security changes, main merges, releases or installation.

Prioritize approved work and legitimate blocker investigation. Research new scope when approved development is completely blocked, without consuming resources needed by approved work. When approved work becomes available, prioritize it again. During cloud outages, limited maintenance restrictions still apply: defer complex research and substantive coding. Standby when no useful authorized work remains. All work must respect existing security, privacy, provider and zero-additional-cost boundaries.

Mature proposals should be surfaced in the existing Approvals & blockers system for owner approval, deferral or denial. No new primary UI page is implied. Keep private runtime data, secrets and unrelated project contents out of Git.

See [PROPOSAL-INDEX.md](PROPOSAL-INDEX.md) and [PROPOSAL-TEMPLATE.md](PROPOSAL-TEMPLATE.md). Six previously recorded UI suggestions are now indexed as ideas only. None is approved or pending approval. See [AGENTS.md](AGENTS.md). UI-06 and UI-07 remain validation topics in the canonical research queue; UI-08 was previously completed as documentation only. D50 voice is approved future scope, not an unapproved idea.
