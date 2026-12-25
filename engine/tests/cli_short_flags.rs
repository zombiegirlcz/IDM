// Short flags for the options people type by hand.
//
// Two of them are not plain clap aliases: `-o` accepts a directory as well as
// a file, and `-lf` is a two-letter flag that clap would read as `-l -f`.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

const IDM: &str = env!("CARGO_BIN_EXE_idm");
const BODY: &str = "short-flag-payload";

fn unique_dir(tag: &str) -> PathBuf {
    static C: AtomicU64 = AtomicU64::new(0);
    let n = C.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("idm_short_{}_{}_{}", tag, std::process::id(), n));
    fs::create_dir_all(&d).unwrap();
    d
}

/// A single-stream origin: no Accept-Ranges, the same body for every path.
fn start_origin() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { continue };
            std::thread::spawn(move || {
                let mut req = Vec::new();
                let mut tmp = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut tmp) {
                        Ok(n) if n > 0 => req.extend_from_slice(&tmp[..n]),
                        _ => return,
                    }
                }
                let body = if req.starts_with(b"HEAD") { "" } else { BODY };
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    BODY.len(),
                    body
                );
            });
        }
    });
    addr
}

/// yt-dlp stand-in: the title comes from the URL, so two videos differ.
fn make_stub(dir: &Path) -> PathBuf {
    let stub = dir.join("yt-dlp");
    fs::write(
        &stub,
        r#"#!/usr/bin/env bash
url="${@: -1}"
if [[ "$1" == "-J" ]]; then
  echo "{\"id\":\"a\",\"title\":\"Title ${url##*=}\",\"ext\":\"mp4\",\"formats\":[{\"format_id\":\"22\",\"ext\":\"mp4\",\"vcodec\":\"avc1\",\"acodec\":\"aac\"}]}"
  exit 0
fi
fmt=""; out=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    -o) out="$2"; shift 2;;
    -f) fmt="$2"; shift 2;;
    *) shift;;
  esac
done
printf 'format=%s' "$fmt" > "$out"
"#,
    )
    .unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
    stub
}

fn idm(cwd: &Path, args: &[&str]) -> Output {
    Command::new(IDM).current_dir(cwd).args(args).output().expect("run idm")
}

#[track_caller]
fn assert_ok(out: &Output) {
    assert!(
        out.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn help_lists_every_short_flag() {
    let out = idm(Path::new("."), &["--help"]);
    let help = String::from_utf8_lossy(&out.stdout).to_string();
    for (short, long) in [
        ("-o", "--output"),
        ("-d", "--output-dir"),
        ("-f", "--format"),
        ("-F", "--list-formats"),
        ("-c", "--resume"),
        ("-n", "--connections"),
        ("-r", "--limit-rate"),
        ("-q", "--queue"),
        ("-b", "--cookies-from-browser"),
        ("-x", "--proxy"),
        ("-a", "--aria2"),
        ("-y", "--yt-dlp"),
        ("-C", "--category-dir"),
        ("-w", "--start-in"),
        ("-t", "--start-at"),
    ] {
        let want = format!("{}, {}", short, long);
        assert!(
            help.lines().any(|l| {
                let l = l.trim_start();
                l == want || l.starts_with(&format!("{} ", want))
            }),
            "--help does not offer `{}`:\n{}",
            want,
            help
        );
    }
    assert!(help.contains("-lf"), "--help must mention -lf:\n{}", help);
}

#[test]
fn lf_and_capital_f_list_the_formats() {
    let dir = unique_dir("lf");
    let stub = make_stub(&dir);
    for flag in ["-lf", "-F"] {
        let out = idm(
            &dir,
            &[flag, "https://youtu.be/watch?v=one", "--yt-dlp-path", stub.to_str().unwrap()],
        );
        assert_ok(&out);
        let v: serde_json::Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("{} must print the format list: {}", flag, e));
        assert_eq!(v["formats"][0]["format_id"], "22");
    }
}

#[test]
fn o_accepts_an_existing_directory() {
    let dir = unique_dir("odir");
    let target = dir.join("target");
    fs::create_dir(&target).unwrap();
    let url = format!("{}/file.bin", start_origin());
    assert_ok(&idm(&dir, &["-o", target.to_str().unwrap(), &url]));
    assert_eq!(fs::read_to_string(target.join("file.bin")).unwrap(), BODY);
}

#[test]
fn o_with_a_trailing_slash_creates_the_directory() {
    let dir = unique_dir("oslash");
    let url = format!("{}/file.bin", start_origin());
    assert_ok(&idm(&dir, &["-o", "new/", &url]));
    assert_eq!(fs::read_to_string(dir.join("new/file.bin")).unwrap(), BODY);
}

#[test]
fn o_still_names_a_file() {
    // The window, the queue and the browser host all pass `-o FILE`.
    let dir = unique_dir("ofile");
    let url = format!("{}/file.bin", start_origin());
    assert_ok(&idm(&dir, &["-o", "renamed.bin", &url]));
    assert_eq!(fs::read_to_string(dir.join("renamed.bin")).unwrap(), BODY);
}

#[test]
fn an_o_directory_wins_over_d_and_category() {
    let dir = unique_dir("owins");
    let url = format!("{}/file.bin", start_origin());
    assert_ok(&idm(&dir, &["-o", "mine/", "-d", "other", "-C", "cat", &url]));
    assert_eq!(fs::read_to_string(dir.join("mine/file.bin")).unwrap(), BODY);
}

#[test]
fn queue_takes_its_directory_from_d_or_o() {
    let dir = unique_dir("queue");
    let origin = start_origin();
    fs::write(dir.join("list.txt"), format!("{0}/a.bin\n{0}/b.bin\n", origin)).unwrap();
    for (flag, target) in [("-d", "viad"), ("-o", "viao/")] {
        assert_ok(&idm(&dir, &["-q", "list.txt", flag, target]));
        for name in ["a.bin", "b.bin"] {
            assert_eq!(fs::read_to_string(dir.join(target).join(name)).unwrap(), BODY);
        }
    }
}

#[test]
fn media_in_a_directory_is_named_after_its_title() {
    // Every YouTube URL ends in `watch`, so URL-derived names collide.
    let dir = unique_dir("title");
    let stub = make_stub(&dir);
    for (flag, target) in [("-d", "viad"), ("-o", "viao/")] {
        for id in ["one", "two"] {
            let url = format!("https://www.youtube.com/watch?v={}", id);
            assert_ok(&idm(
                &dir,
                &["-f", "22", flag, target, "--yt-dlp-path", stub.to_str().unwrap(), &url],
            ));
            let file = dir.join(target).join(format!("Title {}.mp4", id));
            assert_eq!(
                fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {}", file.display(), e)),
                "format=22"
            );
        }
    }
}
