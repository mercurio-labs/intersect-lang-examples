# Language folders

A language folder is everything a page needs to offer one language, in a fixed
layout. Shared code is handed the folder and asks the language's host for
everything else, so it holds no table of languages.

```text
languages/<id>/language.json   display text
languages/<id>/host.wasm       the language's host, when it has one
languages/<id>/starter/        the files of its starter project
languages/<id>/tool.js         its tool, when it has one
```

- **The folder's name is the language's id.** A host answers `initialize` with
  the same id.
- **`language.json`** holds what is true of this build and not of the language:
  `schema` (1), `name` (the title of its card), `language` (what the language is
  called), `description`, and `starter` (the starter project's name). A language
  with no host also lists the `extensions` of its source files; a language with
  a host leaves that, and everything else about the language, to the host.
- **`host.wasm`** is a host built with `intersect_view_host::export_host!`. A
  folder that has one is shown with views; a folder without is shown as source
  files beside its tool.
- **`starter/`** is copied into a new project, file by file.
- **`tool.js`** is an ES module exporting `mount(place, context)`. `place` is the
  element to fill. `context` has `getDocuments()`, giving `{ uri, path, text }`
  for each open buffer, and `openDocument(uri, range)`. `mount` returns
  `refresh()`, `invalidate()` and `dispose()`, which the page calls when the
  files change, when their text changes, and when the tool is closed. A tool
  finds what it needs by address from `import.meta.url`, and may use files
  beside the `languages` folder in the same site, as these do.

## The folders built here

| Folder | Language | Host | Tool |
| --- | --- | --- | --- |
| `fmea` | [FMEA](../../languages/fmea/README.md) | yes | none |
| `studio` | Rcore and Xtext, with the Library example | none | the Toolkit's language tools |
| `petri` | Petri nets | none | simulation and trace replay |
| `stopwatch` | Stopwatch | none | simulation and trace replay |

Each is built from the directory of the same name here: `language.json` and
`tool.js` are copied, and `build.json` says where the starter's files are and,
for a language with a host, which crate builds it. `simulation.js` is the screen
the Petri and Stopwatch tools share; each tool gives it the language's files,
inputs and request.

```sh
python -B tools/build_languages.py --check   # check the sources, build nothing
python -B tools/build_languages.py           # also build the hosts and assemble dist/languages
```

`python -B tools/build_web.py` runs the second after the rest of the site, which
the tools need: the workers, `pkg/` and the Toolkit.
