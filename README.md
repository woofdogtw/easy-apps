# Easy Apps

Small personal apps for Windows and Linux, written in Rust with [gpui-kit](https://crates.io/crates/gpui-kit):

| App | What it does |
|---|---|
| EasyCashAccount（簡易記帳本） | Income and expenses, budgets and statistics |
| EasyHealthRecord（簡易健康紀錄簿） | Weight, blood pressure and blood sugar |
| EasyVocaBook（簡易單字練習本） | Vocabulary books and practice |

Each app keeps its data in SQLite files and can synchronize them through FTP, FTPS, SFTP, Google
Drive or OneDrive.

## Layout

- `doc/<app>/`: the specification (`rust-spec.md`), the database schema (`schema.md`) and the HTML
  prototype (`rust-prototype.html`). `prototype/` builds and tests the prototype, `icons/` has the
  drawings and `make_icon.py`, which turns them into the program icons.
- `rust/`: one Cargo workspace; `apps/<app>/` is one program each, `crates/sync/` the
  synchronization that all of them share.
- `.claude/skills/word-list/`: turns word lists of any format into a vocabulary book.

## Building

```sh
cd rust
cargo test --release -p easyvocabook
cargo run --release -p easyvocabook
./build-windows.sh -p easyvocabook       # from WSL2; PROFILE=dist for the small release build
```

Google Drive and OneDrive need client IDs, see `rust/apps/<app>/oauth/README.md`.

## License

MIT
