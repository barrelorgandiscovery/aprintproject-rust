---
name: i18n
description: >-
  Keeps APrint Studio user-visible copy in English, French, Dutch, and German.
  Use when adding or changing a label, menu, button, hint, status, dialog
  title, or error in aprint-studio, or when the user mentions i18n,
  translation, language, French, Dutch, or German.
---

# Interface languages

Every string a person can read in the studio comes from `crates/aprint-studio/src/i18n.rs`. The languages are English, French, Dutch, and German.

Read `i18n::t()` at the point of drawing. Do not put a new sentence in a widget, a menu, a dialog title, a hover tip, or a status line.

## Adding a message

Add one entry to the `catalog!` block. All four languages are required, in this order:

```rust
save_scale: {
    en: "Save scale",
    fr: "Enregistrer la gamme",
    nl: "Schaal opslaan",
    de: "Skala speichern",
}
```

The key is a Rust identifier, not a keyword (`loop` is `loop_label`). Omitting `en`, `fr`, `nl`, or `de` does not match the macro, so `cargo test -p aprint-studio` fails to compile.

A value that is filled in later uses the same `{name}` tokens in every language:

```rust
opened_book: {
    en: "Opened {name}.",
    fr: "Ouvert : {name}.",
    nl: "Geopend: {name}.",
    de: "Geöffnet: {name}.",
}
```

```rust
crate::i18n::fill(crate::i18n::t().opened_book, &[("name", name)])
```

## What stays untranslated

- The product name APrint Studio.
- Note names (`C5`) and MIDI numbers.
- File extensions and format names: `.book`, `.gamme`, `.instrumentbundle`, MIDI, WAV, JPEG, 2010.
- Stored codes: `INPROGRESS`, `COMPLETED`, `ALL`, `DEFAULT`. Show them through `state_label` or the catalog, not as the raw code.
- The `Display` text of a kernel or format error. Put it in `{err}` inside a translated sentence.
- `mm` and `mm/s`.

## Words

Use the same word in every window.

| English | French | Dutch | German |
|---|---|---|---|
| book | carton d'orgue | boek | Buch |
| scale | gamme | schaal | Skala |
| track | piste | spoor | Spur |
| hole | trou | gat | Loch |
| pipe stop | jeu | register | Register |
| bundle | paquet | bundel | Bündel |

The language picker shows endonyms: English, Français, Nederlands, Deutsch. Those names are not catalog keys.

The book window About menu sits on the right of the menu bar. It has Help, then Language. A standalone instrument editor puts Language on the right of its own menu bar. An instrument editor opened from the studio does not: it follows the studio language. Both share `i18n::set_language`, which also saves the choice. The saved language and `--language` are described in the user-preferences skill. On the desktop, the first launch, with no saved language and no `--language`, is English. In the browser, with no saved language, the studio uses the first of `navigator.languages` that it speaks (`en`, `fr`, `nl`, `de`), otherwise English. Studio tests that call `text(Language::English)` still expect English copy.

## Check

```bash
cargo test -p aprint-studio --lib i18n::
```

That test fails when a translation is empty or when the `{placeholders}` differ between languages. The macro fails earlier when a language line is missing.
