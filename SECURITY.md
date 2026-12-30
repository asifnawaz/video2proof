# Security

video2proof reads files and prints reports. It has no network code, no telemetry and no plug-in loading. It opens no file because a film names it (a texture name in a film is only text). A glTF may name side files; only files below its own folder are read. A video file is read by `ffmpeg` and `ffprobe`, which video2proof starts with a list of arguments, not through a shell.

ffmpeg can read formats that are lists of other files (DASH, HLS, ffconcat, SDP, picture sequences) and would open what they name. So video2proof reads the first bytes itself, before ffmpeg starts:

- Only MP4, MOV, WebM and Matroska are taken, by content and not by the ending of the name. Everything else is refused.
- An MP4 or MOV that keeps its pictures in another file, only points to other movies, or has a packed header that hides whether it does, is refused.
- ffmpeg is then told to use the one reader for that container (`-f`, `-format_whitelist`), to open files only and no address (`-protocol_whitelist file`), and to follow no reference to another file (`-enable_drefs 0`).

A video cannot keep video2proof busy without end. A video longer than 24 hours, with more than 200,000 pictures, or with more than 36 million pixels in a picture is refused with a message that names the limit. A gap between two pictures is held as one picture with its length, so a file with two pictures a day apart is not worked out frame by frame. A video that is not read after an hour is refused too; the clock decides nothing else.

When a video has sound, a second ffmpeg with the same arguments for the file decodes it at the same time, under the same limit of time.

ffmpeg does not outlive video2proof. It is stopped when the reading ends or fails. When video2proof itself is killed, the pipe between them is closed, and ffmpeg ends when it writes its next picture; this holds on Linux, macOS and Windows, but only the Linux case is tested. On Linux `setpriv` (part of util-linux), when it is installed, also makes the system end ffmpeg at once.

The decoders of ffmpeg are still a large piece of code that runs on an untrusted file. Keep ffmpeg up to date, or check a film (`.jsonl`) instead of a video.

Its outside crates are `serde` and `serde_json`.

## What to report

- A film or config that makes video2proof crash, hang, run out of memory, or print something that is not true to its input. Films are untrusted input: the reader must refuse a bad file with exit code 2 and never panic.
- A report that can be turned into code by a viewer (for example a message that breaks out of SARIF or JSON).
- A path or file read that happens without the user asking.

A wrong verdict on a valid film is a correctness bug, not a security issue. Use the false-finding issue template for it.

## How to report

Use the private vulnerability reporting of the repository you got this from: on its page open Security, then "Report a vulnerability". Do not open a public issue for a security fault. Attach the smallest film that shows it.

If that button is missing, the maintainer has not turned the feature on. Open an issue that only asks for a private contact, with no detail of the fault. (Maintainer: turning it on is a step of docs/DESIGN.md, section 11.)

## Supported versions

Only the newest 0.2.x.
