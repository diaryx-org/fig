# fig-config-cli

The `fig` command-line tool: read, edit in place, format, convert and check
configuration files in JSON, YAML, TOML, ZON, figl, INI, dotenv, properties,
plist and NestedText. An edit changes only the bytes it is about, so comments,
key order, quoting and blank lines elsewhere stay as they were.

    cargo install fig-config-cli

```console
$ fig get config.yaml server.port          # print one value
$ fig set config.yaml server.port 8080     # set it, creating the path if need be
$ fig delete config.toml dep.rev           # remove a key
$ fig fmt package.json                     # reformat
$ fig convert config.yaml -o json          # print in another format
$ cat page.yaml | fig --lang yaml set - status done   # edit stdin, print the result
```

`fig help` and `fig help <action>` describe every action and option.

The crate is also a library with one function, `fig_cli::main`, for a binary
that carries several tools. To read and edit configuration from Rust, use
[`fig`](https://crates.io/crates/fig).

Licensed under either of Apache-2.0 or MIT, at your option.
