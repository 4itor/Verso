#!/usr/bin/env python3
"""Browser captures of the Wi-Fi transfer page (crates/verso/src/transfer/
page.html), served by a held headless simulator (sim.WebApp) and taken in
headless Chrome (sim.Chrome) at a desktop and a phone width.

Run cargo build first. Outputs live in gitignored screenshots/web-app/.
"""
import sim

OUT = sim.out_dir('web-app')
WIDTHS = (1100, 390)

SHOTS = [f'Screenshot 2026-12-{d:02} 21.{m:02}.04.png' for d, m in ((9, 14), (10, 2), (11, 47), (12, 30), (13, 5))]
RECORDS = [
    {'quotation': 'The wind had dropped by evening, and the harbour lay as flat as a slate.',
     'chapter': 'Chapter 1', 'created': '2026-11-02 21:14:00'},
    {'quotation': 'Nobody keeps a lighthouse for the view.', 'chapter': 'Chapter 1',
     'note': 'Use this as the epigraph.', 'color': 'blue', 'created': '2026-11-03 08:40:00'},
    {'kind': 'bookmark', 'quotation': 'In the morning the boats went out', 'chapter': 'Chapter 2',
     'created': '2026-11-04 07:05:00'},
    {'quotation': 'She counted the lamps twice, as if one might have slipped away overnight.',
     'chapter': 'Chapter 2', 'style': 'underline', 'created': '2026-11-05 22:31:00'},
]
MORE_RECORDS = [
    {'quotation': 'A lantern burned above the gate until dawn.', 'chapter': 'Chapter 3',
     'color': 'green', 'created': '2026-11-06 19:20:00'},
    {'quotation': 'Every lighthouse keeper keeps a spare wick in the drawer.', 'chapter': 'Chapter 4',
     'note': 'Echoes the harbour passage.', 'color': 'blue', 'created': '2026-11-07 09:15:00'},
]


def main():
    books = sim.books(OUT / 'books', 'search.epub', 'reader.epub')
    data = sim.state(OUT / 'state' / 'web', books)
    # Real Kindle screens as the screenshots: Home, then the reader.
    sim.run(OUT / 'state' / 'home.png', [], sim.state(OUT / 'state' / 'home', books), books)
    sim.screenshots(data, SHOTS, OUT / 'state' / 'home.png')
    with sim.WebApp(data, books) as app, sim.Chrome() as page:
        reader = next(b for b in app.books() if b['path'].endswith('reader.epub'))
        search = next(b for b in app.books() if b['path'].endswith('search.epub'))
        sim.highlights(data, reader['annotation_id'], RECORDS)
        sim.highlights(data, search['annotation_id'], MORE_RECORDS)
        for width in WIDTHS:
            page.goto(app.url, width)
            page.wait('!document.getElementById("app").hidden')
            if width == 390:
                # The phone emulation is coarse: icon buttons are 44 px.
                page.wait("matchMedia('(pointer: coarse)').matches")
                assert page.js("document.querySelector('.icon-btn')"
                               ".getBoundingClientRect().width") >= 44
            page.shot(OUT / f'books-{width}.png')

            page.click('#tab-screenshots')
            page.wait('document.querySelectorAll(".shot img").length === %d' % len(SHOTS))
            page.wait('[...document.querySelectorAll(".shot img")].every((i) => i.complete)')
            page.shot(OUT / f'screenshots-{width}.png')

            # Oldest first: the grid reverses and the viewer follows it,
            # stepping from the oldest to the next-oldest.
            page.click('#shot-sort-oldest')
            page.wait(('location.hash === "#/screenshots?sort=oldest"'
                       ' && document.querySelector(".shot-name").textContent === %r') % SHOTS[0])
            page.shot(OUT / f'screenshots-oldest-{width}.png')
            page.click('.shot-open')
            page.wait(('document.getElementById("shot-viewer-img").complete'
                       ' && document.getElementById("shot-viewer-count").textContent === "1 / %d"') % len(SHOTS)
                      + (' && location.hash === "#/screenshots/" + encodeURIComponent(%r)'
                         ' + "?sort=oldest"') % SHOTS[0])
            page.shot(OUT / f'screenshot-viewer-oldest-{width}.png')
            page.click('#shot-viewer-next')
            page.wait(('document.getElementById("shot-viewer-count").textContent === "2 / %d"') % len(SHOTS)
                      + (' && location.hash === "#/screenshots/" + encodeURIComponent(%r)'
                         ' + "?sort=oldest"') % SHOTS[1])
            page.js('document.getElementById("shot-viewer-close").click()')
            page.click('#shot-sort-newest')
            page.wait(('location.hash === "#/screenshots"'
                       ' && document.querySelector(".shot-name").textContent === %r') % SHOTS[-1])

            page.click('.shot-open')
            page.wait('document.getElementById("shot-viewer-img").complete')
            page.shot(OUT / f'screenshot-viewer-{width}.png')
            page.click('#shot-viewer-delete')
            page.wait('!document.getElementById("confirm-backdrop").hidden')
            page.shot(OUT / f'screenshot-viewer-delete-{width}.png')
            page.js('document.getElementById("confirm-cancel").click()')
            page.js('document.getElementById("shot-viewer-close").click()')

            page.click('#tab-highlights')
            page.wait('document.querySelectorAll(".hl-open").length === 2')
            page.shot(OUT / f'highlights-{width}.png')
            page.js(f'{{ const b = [...document.querySelectorAll(".hl-open")]'
                    f'.find((el) => el.textContent.includes({reader["metadata"]["title"]!r})); b.click(); }}')
            page.wait('document.querySelector("#hl-preview-body .hlp-list")')
            page.shot(OUT / f'highlights-preview-{width}.png')
            page.js('{ const s = document.getElementById("hl-preview-search");'
                    ' s.value = "lighthouse"; s.dispatchEvent(new Event("input", { bubbles: true })); }')
            page.wait('document.querySelector("#hl-preview-body").textContent.includes("lighthouse")'
                      ' && !document.querySelector("#hl-preview-body").textContent.includes("wind had dropped")')
            page.shot(OUT / f'highlights-preview-search-{width}.png')
            page.js('document.getElementById("hl-preview-close").click()')

            page.click('#hl-mode-all')
            page.wait('document.querySelectorAll("#hl-all-list .hl-all-book").length === 6')
            page.shot(OUT / f'highlights-all-{width}.png')
            page.js('{ const s = document.getElementById("hl-all-search");'
                    ' s.value = "lighthouse"; s.dispatchEvent(new Event("input", { bubbles: true })); }')
            page.click('#hl-all-chips .chip[data-chip-value="blue"]')
            page.wait('document.querySelectorAll("#hl-all-list .hl-all-book").length === 2'
                      ' && location.hash === "#/highlights/all?q=lighthouse&color=blue"')
            page.shot(OUT / f'highlights-all-search-{width}.png')
            page.click('#hl-mode-books')

            # A lock and an info icon say why in a tip beside them: hovered
            # at desktop width, tapped on the phone.
            page.click('#tab-files')
            page.wait('filesData && document.querySelector("#files-list ul, #files-list .empty")')
            page.js('filesData = { ...filesData, writable: true, entries: ['
                    '{ name: "documents", path: "documents", dir: true, protected: true, modified: 1.79e9 },'
                    '{ name: "fonts", path: "fonts", dir: true, writable: true, modified: 1.79e9 },'
                    '{ name: "verso", path: "verso", dir: true, readonly: true, modified: 1.79e9 }] };'
                    ' renderFiles()')
            for row, name in ((1, 'info'), (3, 'lock')):
                x, y = page.js(f'(() => {{ const r = document.querySelector("#files-list li:nth-child({row}) .why")'
                               '.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()')
                if width == 390:
                    page.send('Input.dispatchTouchEvent', type='touchStart', touchPoints=[{'x': x, 'y': y}])
                    page.send('Input.dispatchTouchEvent', type='touchEnd', touchPoints=[])
                else:
                    page.send('Input.dispatchMouseEvent', type='mouseMoved', x=x, y=y)
                page.wait('!document.getElementById("files-why").hidden')
                assert page.js('document.getElementById("files-notices").children.length') == 0
                page.shot(OUT / f'files-{name}-{width}.png')
            if width == 390:
                page.send('Input.dispatchTouchEvent', type='touchStart', touchPoints=[{'x': 195, 'y': 5}])
                page.send('Input.dispatchTouchEvent', type='touchEnd', touchPoints=[])
            else:
                page.send('Input.dispatchMouseEvent', type='mouseMoved', x=5, y=5)
            page.wait('document.getElementById("files-why").hidden')
    print(OUT)


if __name__ == '__main__':
    main()
