import { Compass, KeyRound, ShieldCheck } from "lucide-react";
import { Badge, Button, Panel } from "@/components/ui/primitives";
import type { CredentialStatus } from "@/types/aether";

interface ExploreWorkspaceProps {
  civitaiTokenStatus: CredentialStatus | undefined;
  civitaiRedTokenStatus: CredentialStatus | undefined;
  onOpenSecuritySettings: () => void;
}

export function ExploreWorkspace({
  civitaiTokenStatus,
  civitaiRedTokenStatus,
  onOpenSecuritySettings,
}: ExploreWorkspaceProps) {
  return (
    <div className="flex h-full flex-col overflow-y-auto p-6">
      <div className="mx-auto flex w-full max-w-3xl flex-1 flex-col justify-center space-y-5">
        <div className="space-y-2">
          <div className="flex items-center gap-2">
            <Compass className="h-5 w-5 text-accent" />
            <h1 className="text-lg font-semibold text-text-primary">
              Explore — Civitai &amp; Civitai Red
            </h1>
            <Badge tone="info">Milestone 2</Badge>
          </div>
          <p className="text-xs leading-relaxed text-text-secondary">
            Remote Civitai discovery, model preview galleries, SHA-256 verified downloads, and{" "}
            <span className="font-medium text-text-primary">Download &amp; Use</span> automation are scheduled strictly for Milestone 2 so Milestone 1 stays focused on local generation integrity.
          </p>
        </div>

        <Panel className="space-y-3 p-4">
          <div className="text-xs font-semibold text-text-primary">
            Milestone 2 API Compliance Commitments
          </div>
          <ul className="list-disc space-y-1.5 pl-4 text-xs text-text-secondary">
            <li>
              Queries strictly official documented REST endpoints (
              <span className="font-mono text-text-primary">civitai.com/api/v1</span> and{" "}
              <span className="font-mono text-text-primary">civitai.red/api/v1</span> when authorized).
            </li>
            <li>
              No scraping, no bypassing access controls, and full backoff handling for HTTP{" "}
              <span className="font-mono">429</span> / <span className="font-mono">503</span>.
            </li>
            <li>
              API-honest search centered on Models, Versions, and Preview Galleries (since{" "}
              <span className="font-mono">/api/v1/images</span> does not offer arbitrary free-text prompt search).
            </li>
            <li>
              Zero fabricated search results or placeholder catalog items are displayed offline.
            </li>
          </ul>
        </Panel>

        <Panel className="flex flex-wrap items-center justify-between gap-4 p-4">
          <div className="flex items-start gap-3">
            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-surface-elevated text-accent">
              <KeyRound className="h-4 w-4" />
            </div>
            <div className="space-y-1">
              <div className="text-xs font-semibold text-text-primary">
                Credential Readiness (Windows Credential Manager / DPAPI)
              </div>
              <div className="flex flex-wrap items-center gap-2 text-[11px] text-text-secondary">
                <span>
                  Civitai:{" "}
                  {civitaiTokenStatus?.configured ? (
                    <Badge tone="success">Configured ({civitaiTokenStatus.hint})</Badge>
                  ) : (
                    <Badge tone="neutral">Not set</Badge>
                  )}
                </span>
                <span>
                  Civitai Red:{" "}
                  {civitaiRedTokenStatus?.configured ? (
                    <Badge tone="success">Configured ({civitaiRedTokenStatus.hint})</Badge>
                  ) : (
                    <Badge tone="neutral">Not set</Badge>
                  )}
                </span>
              </div>
            </div>
          </div>
          <Button variant="secondary" size="sm" onClick={onOpenSecuritySettings}>
            <ShieldCheck className="h-3.5 w-3.5" />
            <span>Manage Tokens</span>
          </Button>
        </Panel>
      </div>
    </div>
  );
}
