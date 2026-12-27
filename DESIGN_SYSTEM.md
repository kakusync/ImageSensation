# Aether Studio — Design System

Minimalist dark workstation aesthetic optimized for `1920 × 1080` laptop screens and Windows DPI scaling. Avoids glassmorphism, heavy gradients, oversized cards, and decorative KPI dashboards.

## Color Tokens

| Token | Hex | Usage |
|---|---|---|
| Canvas Primary | `#0D0F13` | Main preview stage & root background |
| Sidebar | `#111318` | Left navigation rail, top canvas strip, bottom telemetry bar |
| Surface Secondary | `#15181E` | Side control panel & settings panels |
| Surface Elevated | `#1B1E26` | Modals, popovers, active cards, dropdowns |
| Input | `#20232C` | Text inputs, selects, prompt editors |
| Border Default | `#2A2E38` | Dividers & panel borders |
| Border Active | `#494364` | Active navigation & hovered card borders |
| Text Primary | `#F1F3F7` | Primary copy & headings |
| Text Secondary | `#A0A7B4` | Labels & secondary metadata |
| Text Muted | `#80899A` | Hints, inactive icons, technical annotations |
| Primary Accent | `#8B7CF6` | Primary CTAs, focus rings, sliders, active badges |
| Accent Hover | `#A294FF` | Hover state for accent actions |
| Success | `#4ADE80` | Connected backend, available folder, verified state |
| Warning | `#FBBF24` | Preview banner, moderate VRAM estimate, disconnected drive |
| Error | `#F87171` | Failed requests, pickle security risk, destructive actions |
| Info | `#60A5FA` | Informational states, milestone labels |

## Typography (Bundled Offline)
- **UI Sans:** `Inter` (`@fontsource/inter`, weights 400–700)
- **Monospace:** `JetBrains Mono` (`@fontsource/jetbrains-mono`, weights 400–500) — prompts, weights, seeds, hashes, file sizes, telemetry, and logs

## Layout & Interaction Rules
- Radii: `6px`–`12px`
- Motion: `150–250ms`, strictly respects `prefers-reduced-motion`
- Focus: Visible `2px` `#8B7CF6` keyboard focus indicator (`:focus-visible`)
- Navigation: 6-item collapsible left rail (`Create`, `Explore`, `Library`, `Gallery`, `Activity`, `Settings`) + compact bottom telemetry bar
