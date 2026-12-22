# Translating Verso

Thank you for helping translate Verso. This guide explains how to add a new
language or update an existing one. You don't need to know Rust, change any
code or install anything: a translation is one text file, and you can send it
from your browser.

## Where the text lives

Verso's interface text lives in [`crates/verso/locales/`](crates/verso/locales),
one file per language, in the [Fluent](https://projectfluent.org/) format.
`en.ftl` is English, `ru.ftl` is Russian, `ca.ftl` is Catalan, `pt-BR.ftl`
is Brazilian Portuguese, `pt-PT.ftl` is European Portuguese, `bg.ftl` is
Bulgarian, `es.ftl` is Spanish, `fr.ftl` is French and `tr.ftl` is Turkish. English is
the source: every other file translates the messages in `en.ftl`.

Each line such as `action-save = Save` is one message. The part before the `=`
is the message ID, which Verso uses to find the text. The part after it is the
text you translate. Lines starting with `#` are comments. Some explain where
a message appears or what it means; you don't need to translate them.
Messages whose ID starts with `web-` are the Wi-Fi transfer web page, which
opens in a browser rather than on the Kindle.

Any text editor works, as long as it saves the file as UTF-8. GitHub's own
editor works too, in your browser. For a large translation, we recommend
[VS Code](https://code.visualstudio.com). Optionally install
[Fluent extension](https://marketplace.visualstudio.com/items?itemName=macabeus.vscode-fluent)
(`macabeus.vscode-fluent`). It colors the syntax and marks mistakes as you
type.

## Adding a language

1. Copy `en.ftl` to `<code>.ftl` in the same folder. `<code>` is the
   language's code, such as `de.ftl` for German or `pt-BR.ftl` for Brazilian
   Portuguese. Verso picks up the new file when it is built.
2. Set `locale-name` to the language's name in that language, such as
   `Deutsch`. This is the name shown in the language setting.
3. Set `decimal-separator` to the character between the whole and the
   fractional part of a number. It is `,` in German, so 6.1 MB shows as
   6,1 MB.
4. Translate the text after each `=`. Keep the message IDs exactly as they
   are. Keep every variable, such as `{ $title }`, exactly as it is too. You
   can move a variable to wherever it fits in your sentence.
5. Keep each translation about as long as the English text. Kindle screens are
   small, and buttons, menu rows and titles have no room to spare. A slightly
   longer text is usually fine; a much longer one may not fit.
6. For text that depends on a number, use Fluent's plural selectors with the
   categories your language needs (`one`, `few`, `many`, `other`, …). Keep
   the `*` in front of the default category:

   ```
   browse-count-books =
       { $count ->
           [one] { $count } Buch
          *[other] { $count } Bücher
       }
   ```

   The [Fluent syntax guide](https://projectfluent.org/fluent/guide/) explains
   selectors and the rest of the format.

You don't have to translate everything at once. Any message missing from your
file shows in English, so a partial translation is fine to send.

## Updating a translation

English text changes as Verso grows, so translations fall behind over time.
When updating a file, compare it with the current `en.ftl`:

- **New messages** are in `en.ftl` but not in your file. Add and translate them.
- **Changed messages** get a new ID when their meaning changes. The old ID
  disappears from `en.ftl`, and the new one shows up as a new message.
- **Removed messages** are gone from `en.ftl`. Delete them from your file too,
  because the pull request checks fail on IDs that English no longer has.

## Sending it

Open a pull request on [GitHub](https://github.com/ShaderCompilation/Verso)
with your `.ftl` file. You can do it all on the GitHub website. To add a
language, open `crates/verso/locales/` and use **Add file**. To update one,
open its file and click the pencil icon. GitHub then copies the repository to
your account and opens the pull request for you.

When you open the pull request, automatic checks test your file. They check
that it is valid Fluent and that it uses only the message IDs and variables
that English has. They also lay out every screen (the Welcome screen, settings
rows, buttons, prompts) in your language, on every supported Kindle screen
size. If a translation is too long to fit, the checks name it. Shorten that
text, but don't abbreviate it so much that readers can't recognize it. If you
contribute for the first time, the checks start after a maintainer approves
them.

If you're not sure about a phrase, say so in the pull request.

Before merging, a maintainer reviews the file. The review adds the messages
that English gained since your copy, fixes plural forms and terms, and
shortens text that doesn't fit. Corrections after that are welcome as an
issue or a pull request.
