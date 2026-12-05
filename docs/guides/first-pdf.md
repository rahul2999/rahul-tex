# Build your first PDF

Start with a complete document containing a heading, formatted text and a displayed equation. You can use either input extension throughout this guide.
{ .intro }

## Save the source

Save this example as `hello.tex`, or download the [`.tex` example](../../examples/hello.tex) or the [`.rv` example](../../examples/hello.rv).

```latex title="hello.tex"
--8<-- "examples/hello.tex"
```

## Compile the file

From the directory containing the source, run the command that matches its name.

=== "hello.tex"

    ```sh
    rahul-tex build hello.tex
    ```

=== "hello.rv"

    ```sh
    rahul-tex build hello.rv
    ```

The CLI prints `hello.pdf`. Open that file in a PDF viewer. You should see the “Hello, Rahul TeX” heading and the equation underneath the paragraph. Both source names use the same output path.

## Check an edit

Change the heading, save the source, and check the document before writing a new PDF.

```sh
rahul-tex check hello.tex
```

A successful check exits quietly. Run `rahul-tex build hello.tex` to replace the PDF. If a command or package is unsupported, the CLI reports a diagnostic and preserves the last successful output. [Read compiler diagnostics](../reference/cli.md#diagnostics-and-exit-codes)

## Preview while editing

Open the project folder in desktop VS Code, install the extension, and run **Rahul TeX: Build and Preview**. Enable **Rahul Tex: Rebuild Preview On Save** to refresh the open PDF as you save edits. [Set up the editor](../../editors/vscode/README.md)
