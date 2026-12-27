import * as React from "react";
import { History, Redo2, Undo2 } from "lucide-react";
import { estimateTokenCount, cn } from "@/lib/utils";
import { Button } from "@/components/ui/primitives";
import * as Popover from "@radix-ui/react-popover";

interface PromptEditorProps {
  id: string;
  label: string;
  value: string;
  placeholder: string;
  onChange: (next: string) => void;
  minRows?: number;
  maxRows?: number;
  history?: string[];
  canUndo?: boolean;
  canRedo?: boolean;
  onUndo?: () => void;
  onRedo?: () => void;
  onSelectHistory?: (prompt: string) => void;
}

/** Renders inline highlight spans for A1111/Forge weights `(tag:1.2)` and `<lora:name:0.8>`. */
function renderHighlighted(text: string): React.ReactNode {
  if (!text) return null;
  const pattern = /(<lora:[^>]+>|\([^()]+:[0-9.]+\)|\[[^[\]]+\])/g;
  const parts = text.split(pattern);
  return parts.map((part, idx) => {
    if (part.startsWith("<lora:") && part.endsWith(">")) {
      return (
        <span key={idx} className="rounded bg-accent-subtle text-accent-hover">
          {part}
        </span>
      );
    }
    if (part.startsWith("(") && part.endsWith(")") && part.includes(":")) {
      return (
        <span key={idx} className="rounded bg-status-info/15 text-status-info">
          {part}
        </span>
      );
    }
    if (part.startsWith("[") && part.endsWith("]")) {
      return (
        <span key={idx} className="rounded bg-status-warning/10 text-status-warning">
          {part}
        </span>
      );
    }
    return <span key={idx}>{part}</span>;
  });
}

export function PromptEditor({
  id,
  label,
  value,
  placeholder,
  onChange,
  minRows = 3,
  maxRows = 9,
  history = [],
  canUndo = false,
  canRedo = false,
  onUndo,
  onRedo,
  onSelectHistory,
}: PromptEditorProps) {
  const textareaRef = React.useRef<HTMLTextAreaElement>(null);
  const overlayRef = React.useRef<HTMLDivElement>(null);

  // Auto-expand height smoothly within bounds
  React.useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    const lineHeight = 20.15;
    const minH = minRows * lineHeight + 16;
    const maxH = maxRows * lineHeight + 16;
    el.style.height = `${Math.min(Math.max(el.scrollHeight, minH), maxH)}px`;
  }, [value, minRows, maxRows]);

  const syncScroll = () => {
    if (overlayRef.current && textareaRef.current) {
      overlayRef.current.scrollTop = textareaRef.current.scrollTop;
    }
  };

  const tokens = estimateTokenCount(value);

  return (
    <div className="space-y-1.5">
      <div className="flex items-center justify-between gap-2">
        <label htmlFor={id} className="text-[11px] font-medium text-text-secondary">
          {label}
        </label>
        <div className="flex items-center gap-1">
          {onUndo && (
            <Button
              type="button"
              variant="ghost"
              size="iconSm"
              className="h-6 w-6"
              disabled={!canUndo}
              onClick={onUndo}
              title="Undo prompt edit"
              aria-label="Undo prompt edit"
            >
              <Undo2 className="h-3 w-3" />
            </Button>
          )}
          {onRedo && (
            <Button
              type="button"
              variant="ghost"
              size="iconSm"
              className="h-6 w-6"
              disabled={!canRedo}
              onClick={onRedo}
              title="Redo prompt edit"
              aria-label="Redo prompt edit"
            >
              <Redo2 className="h-3 w-3" />
            </Button>
          )}
          {onSelectHistory && (
            <Popover.Root>
              <Popover.Trigger asChild>
                <Button
                  type="button"
                  variant="ghost"
                  size="iconSm"
                  className="h-6 w-6"
                  title="Prompt history"
                  aria-label="Prompt history"
                >
                  <History className="h-3 w-3" />
                </Button>
              </Popover.Trigger>
              <Popover.Portal>
                <Popover.Content
                  align="end"
                  sideOffset={4}
                  className="z-50 max-h-64 w-80 overflow-y-auto rounded-lg border border-border bg-surface-elevated p-2 shadow-xl"
                >
                  <div className="mb-1.5 px-1 text-[10px] font-medium uppercase tracking-wider text-text-muted">
                    Session Prompt History
                  </div>
                  {history.length === 0 ? (
                    <div className="px-2 py-4 text-center text-[11px] text-text-muted">
                      No prompts submitted in this session yet.
                    </div>
                  ) : (
                    <div className="space-y-1">
                      {history.map((item, i) => (
                        <button
                          key={i}
                          type="button"
                          onClick={() => onSelectHistory(item)}
                          className="w-full rounded-md border border-transparent px-2 py-1.5 text-left font-mono text-[11px] text-text-secondary hover:border-border hover:bg-surface hover:text-text-primary line-clamp-2"
                        >
                          {item}
                        </button>
                      ))}
                    </div>
                  )}
                </Popover.Content>
              </Popover.Portal>
            </Popover.Root>
          )}
          <span
            className="ml-1 font-mono text-[10px] text-text-muted"
            title="Estimated CLIP tokens (approximate client-side count)"
          >
            {value.length}ch · ~{tokens}tok
          </span>
        </div>
      </div>

      <div className="relative rounded-md border border-border bg-surface-input focus-within:border-accent focus-within:ring-1 focus-within:ring-accent">
        {/* Highlight mirror behind transparent textarea text */}
        <div
          ref={overlayRef}
          aria-hidden="true"
          className="prompt-editor-metrics pointer-events-none absolute inset-0 overflow-hidden px-2.5 py-2 text-text-primary"
        >
          {value ? renderHighlighted(value) : null}
          {/* Preserve trailing newline height */}
          {value.endsWith("\n") ? "\n" : null}
        </div>
        <textarea
          ref={textareaRef}
          id={id}
          value={value}
          onChange={(e) => onChange(e.target.value)}
          onScroll={syncScroll}
          placeholder={placeholder}
          spellCheck={false}
          className={cn(
            "prompt-editor-metrics relative block w-full resize-none bg-transparent px-2.5 py-2 text-transparent caret-text-primary placeholder:text-text-muted focus:outline-none",
          )}
        />
      </div>
    </div>
  );
}
