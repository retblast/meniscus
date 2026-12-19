# Typography

Use the user's font settings. A role describes the purpose of text. The user's
preferences and the platform font resolver select the installed family.

| Role | Use | System fallback |
| --- | --- | --- |
| Interface | Controls, navigation, labels and general UI | `system-ui` or the configured sans-serif family |
| Serif | Reading and document text that requests serif | `serif` |
| Monospace | Code, terminals and aligned technical text | `monospace` |
| Emoji | Emoji sequences in any role | `emoji` |

The shell owns the four suite-wide family preferences. Each role supports a
system default and an explicit family. Apps inherit those preferences. A user
can reset a role without changing the others. Resolve absent or unavailable
families through the system. Keep text readable when the shell is absent.

Most applications need no font settings page. A browser can offer separate
document fonts. An editor can select a code font. A terminal can select its
grid font. Keep those overrides scoped to content. Continue to use the shared
interface role for menus and controls.

Respect the platform fallback chain for missing glyphs. Preserve colour emoji,
combining marks, variation selectors and joined sequences. Recompute layout
when a family changes. Test clipping, baseline alignment and focus targets
with narrow and wide fonts. Check cell metrics independently in a terminal.

For HTML and native comparisons, record the requested role, resolved family,
font file or version, weight, size, scale, line height and fallback choices.
Use the same environment for both renders. Report unresolved differences.
