# Website rendering

Vide can show a web document inside the same Vulkan window as the rest of the interface. `html_view` draws an HTML string. `browser` adds an address bar, history and link navigation.

Scripts are not executed. The renderer keeps headings, paragraphs, links, lists, tables, images, preformatted text and horizontal rules.

## Smallest example

```rust,ignore
html_view("<h1>Hello</h1><p>Welcome.</p>")
```

```rust,ignore
{{#include ../../../examples/browser.rs:browser}}
```

Run `cargo run --example browser`. The example opens `examples/assets/page.html`. Type another `http`, `https` or file path and choose **Go**.

## Options

| Function | Use |
| --- | --- |
| `html_view(html)` | Draw HTML you already have |
| `browser(url)` | Fetch a URL and follow links |
| `fetch` and `parse_html` | Load or parse a document in your own code |

Fetches stop at 4 MiB and 15 seconds. `javascript:` and other schemes are rejected.

## Realistic example

The browser example loads the sample page, then lets you follow the link back to the same file. Remote images download on a worker thread and appear when they arrive.

## Platform differences and limitations

The same renderer runs on Windows, macOS and Linux. It is a document viewer, not a full browser: there is no JavaScript, CSS layout, cookies or form submit. Native web views were left out because they do not composite cleanly with Vide's Vulkan surface on every platform.

## Common mistakes

- Expecting a modern single-page app to run. Those pages need a script engine.
- Pointing `browser` at a relative path that does not exist. The status line then shows the fetch error.

## See also

- [Tables](tables.md)
- [Images](images.md)
- [`examples/browser.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/browser.rs)
