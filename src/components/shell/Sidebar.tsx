import {
  Activity,
  Compass,
  FolderOpen,
  Images,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Sparkles,
} from "lucide-react";
import { cn } from "@/lib/utils";
import type { WorkspaceId } from "@/types/aether";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/primitives";

interface NavItem {
  id: WorkspaceId;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
  badge?: string | number;
}

interface SidebarProps {
  active: WorkspaceId;
  collapsed: boolean;
  isGenerating: boolean;
  modelCount: number;
  onSelect: (w: WorkspaceId) => void;
  onToggleCollapse: () => void;
}

export function Sidebar({
  active,
  collapsed,
  isGenerating,
  modelCount,
  onSelect,
  onToggleCollapse,
}: SidebarProps) {
  const items: NavItem[] = [
    { id: "create", label: "Create", icon: Sparkles },
    { id: "explore", label: "Explore", icon: Compass },
    {
      id: "library",
      label: "Library",
      icon: FolderOpen,
      badge: modelCount > 0 ? modelCount : undefined,
    },
    { id: "gallery", label: "Gallery", icon: Images },
    {
      id: "activity",
      label: "Activity",
      icon: Activity,
      badge: isGenerating ? "1" : undefined,
    },
    { id: "settings", label: "Settings", icon: Settings },
  ];

  return (
    <aside
      className={cn(
        "flex h-full shrink-0 flex-col border-r border-border bg-sidebar transition-[width] duration-200",
        collapsed ? "w-[56px]" : "w-[200px]",
      )}
    >
      {/* Brand header */}
      <div
        className={cn(
          "flex h-12 shrink-0 items-center border-b border-border px-3",
          collapsed ? "justify-center px-0" : "justify-between",
        )}
      >
        <div className="flex items-center gap-2 overflow-hidden">
          <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-accent-border bg-accent-subtle text-accent">
            <span className="font-mono text-xs font-bold">A</span>
          </div>
          {!collapsed && (
            <div className="min-w-0 leading-tight">
              <div className="truncate text-[13px] font-semibold text-text-primary">
                Aether Studio
              </div>
              <div className="truncate font-mono text-[10px] text-text-muted">
                Local M1
              </div>
            </div>
          )}
        </div>
      </div>

      {/* 6 primary workspaces */}
      <nav aria-label="Primary workspaces" className="flex flex-1 flex-col gap-1 p-2">
        {items.map((item) => {
          const Icon = item.icon;
          const isActive = active === item.id;
          const button = (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelect(item.id)}
              aria-current={isActive ? "page" : undefined}
              className={cn(
                "group relative flex h-9 w-full items-center rounded-md text-xs font-medium transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent",
                collapsed ? "justify-center px-0" : "gap-2.5 px-2.5",
                isActive
                  ? "bg-surface-elevated text-text-primary border border-border-active"
                  : "border border-transparent text-text-secondary hover:bg-surface hover:text-text-primary",
              )}
            >
              <Icon
                className={cn(
                  "h-4 w-4 shrink-0",
                  isActive ? "text-accent" : "text-text-muted group-hover:text-text-primary",
                )}
              />
              {!collapsed && <span className="truncate">{item.label}</span>}
              {item.badge !== undefined && !collapsed && (
                <span
                  className={cn(
                    "ml-auto rounded px-1.5 py-0.5 font-mono text-[10px]",
                    item.id === "activity" && isGenerating
                      ? "bg-accent-subtle text-accent-hover border border-accent-border"
                      : "bg-surface-input text-text-muted",
                  )}
                >
                  {item.badge}
                </span>
              )}
              {item.badge !== undefined && collapsed && item.id === "activity" && isGenerating && (
                <span className="absolute right-1.5 top-1.5 h-1.5 w-1.5 rounded-full bg-accent" />
              )}
            </button>
          );

          if (!collapsed) return button;
          return (
            <Tooltip key={item.id} delayDuration={200}>
              <TooltipTrigger asChild>{button}</TooltipTrigger>
              <TooltipContent side="right">{item.label}</TooltipContent>
            </Tooltip>
          );
        })}
      </nav>

      {/* Collapse toggle */}
      <div className="border-t border-border p-2">
        <button
          type="button"
          onClick={onToggleCollapse}
          aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          className={cn(
            "flex h-8 w-full items-center rounded-md text-[11px] text-text-muted transition-colors hover:bg-surface hover:text-text-primary",
            collapsed ? "justify-center px-0" : "gap-2 px-2.5",
          )}
        >
          {collapsed ? (
            <PanelLeftOpen className="h-4 w-4" />
          ) : (
            <>
              <PanelLeftClose className="h-4 w-4" />
              <span>Collapse</span>
            </>
          )}
        </button>
      </div>
    </aside>
  );
}
