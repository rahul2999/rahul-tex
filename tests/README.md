# Test plan

Use these checks as the editor and compiler integration land. Run the first-launch flow on a clean account or Mac so an installed TeX distribution and a warm package cache cannot hide setup problems.

| Scenario | Expected result |
| --- | --- |
| Open and compile the [example](../examples/hello.rv) | A PDF appears in the preview and alongside the source. |
| Open and compile the same contents as `hello.tex` | The PDF builds and a regular save retains the `.tex` extension. |
| Compile a source with a relative `\input` or image path | The compiler resolves the dependency from the source directory. |
| Introduce a LaTeX error after a successful build | The compiler reports the error location and the last successful PDF stays visible and unchanged on disk. |
| Save a `.rv` document as `.tex` | The file keeps its LaTeX contents and opens in standard LaTeX tooling. |
