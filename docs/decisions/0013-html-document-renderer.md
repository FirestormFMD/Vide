# 0013. HTML document renderer instead of a native web view

Status: Accepted, 2027-01-01

## Context

Vide 1.0 listed embedding web content as out of scope. Applications still need to show help pages, local HTML and simple remote documents. A native web view such as the system WebKit or WebView2 control would run JavaScript, but it is a separate compositor surface. On Linux with winit and Wayland that overlay is unreliable, and on every platform it sits outside Vide's Vulkan frame.

## Decision

Vide renders a document, not a full browser.

- `vide-html` fetches `http`, `https` and files, with a size and time limit, and parses HTML with html5ever.
- `html_view` and `browser` draw the parsed document with ordinary Vide widgets, so it shares the Vulkan window, themes and accessibility tree.
- Scripts, CSS layout, cookies and form posts stay out of scope.
- Tables and charts landed in the same change because documents and dashboards both need them.

## Consequences

- Website rendering works the same on Windows, macOS and Linux.
- Pages that need JavaScript will not run. Apps that need a full browser should open the system browser.
- The architecture no longer lists embedding web content as out of scope; a scripted browser engine remains out of scope.
