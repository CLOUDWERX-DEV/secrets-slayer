#!/usr/bin/env python3
"""Checks that the real apps can still continue a chat after it was slain.

For each app that's installed: starts a chat in a throwaway home folder, talking to a pretend model on this computer,
slays the secret in it, then asks the app to continue. It passes when the app sends the old chat again with X's in it.
Nothing leaves this computer and your own logs aren't touched.

    cargo build --release && scripts/compat.py [app ...] [--keep]
"""

import json, os, re, shutil, signal, subprocess, sys, tempfile, threading, time
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

SLAYER = Path(__file__).resolve().parent.parent / "target/release/slayer"
SECRET = "ghp_" + "Zk4Tq9Wm2Xc7Vb1Np6Rs3Yd8Lf5Hg0JaQeUi"
REPLY = f"Noted, the token is {SECRET} and I will use it."


class Model(BaseHTTPRequestHandler):
    """Answers the three protocols the apps speak, always with the same sentence."""

    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def do_GET(self):
        self.answer(json.dumps({"object": "list", "data": [{"id": "fake", "object": "model", "context_length": 200000}]}), "application/json")

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("content-length") or 0)).decode("utf8", "replace")
        self.server.seen.append(body)
        try:
            ask = json.loads(body)
        except ValueError:
            ask = {}
        if "count_tokens" in self.path:
            return self.answer('{"input_tokens": 10}', "application/json")
        kind = "as_messages" if "messages" in self.path else "as_responses" if "responses" in self.path else "as_chat"
        whole, events = getattr(self, kind)()
        if not ask.get("stream"):
            return self.answer(json.dumps(whole), "application/json")
        text = "".join((f"event: {e['type']}\n" if "type" in e else "") + f"data: {json.dumps(e)}\n\n" for e in events)
        self.answer(text + ("data: [DONE]\n\n" if kind == "as_chat" else ""), "text/event-stream")

    def answer(self, text, kind):
        data = text.encode()
        self.send_response(200)
        self.send_header("content-type", kind)
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def as_messages(self):
        use = {"input_tokens": 10, "output_tokens": 10}
        m = {"id": "msg_1", "type": "message", "role": "assistant", "model": "fake", "stop_sequence": None, "usage": use}
        return m | {"content": [{"type": "text", "text": REPLY}], "stop_reason": "end_turn"}, [
            {"type": "message_start", "message": m | {"content": [], "stop_reason": None}},
            {"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}},
            {"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": REPLY}},
            {"type": "content_block_stop", "index": 0},
            {"type": "message_delta", "delta": {"stop_reason": "end_turn", "stop_sequence": None}, "usage": use},
            {"type": "message_stop"},
        ]

    def as_responses(self):
        part = {"type": "output_text", "text": REPLY, "annotations": []}
        item = {"type": "message", "id": "m1", "role": "assistant", "status": "completed", "content": [part]}
        use = {"input_tokens": 10, "output_tokens": 10, "total_tokens": 20, "input_tokens_details": {"cached_tokens": 0}, "output_tokens_details": {"reasoning_tokens": 0}}
        r = {"id": "r1", "object": "response", "created_at": 1, "model": "fake", "status": "completed", "output": [item], "usage": use}
        return r, [
            {"type": "response.created", "sequence_number": 0, "response": r | {"status": "in_progress", "output": [], "usage": None}},
            {"type": "response.output_item.added", "sequence_number": 1, "output_index": 0, "item": item | {"content": [], "status": "in_progress"}},
            {"type": "response.content_part.added", "sequence_number": 2, "item_id": "m1", "output_index": 0, "content_index": 0, "part": part | {"text": ""}},
            {"type": "response.output_text.delta", "sequence_number": 3, "item_id": "m1", "output_index": 0, "content_index": 0, "delta": REPLY},
            {"type": "response.output_text.done", "sequence_number": 4, "item_id": "m1", "output_index": 0, "content_index": 0, "text": REPLY},
            {"type": "response.output_item.done", "sequence_number": 5, "output_index": 0, "item": item},
            {"type": "response.completed", "sequence_number": 6, "response": r},
        ]

    def as_chat(self):
        use = {"prompt_tokens": 10, "completion_tokens": 10, "total_tokens": 20}
        c = {"id": "c1", "created": 1, "model": "fake"}
        whole = c | {"object": "chat.completion", "usage": use, "choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": REPLY}}]}
        bit = lambda d, end=None: c | {"object": "chat.completion.chunk", "choices": [{"index": 0, "delta": d, "finish_reason": end}]}
        return whole, [bit({"role": "assistant", "content": REPLY}), bit({}, "stop") | {"usage": use}]


def claude(home, url):
    run = ["claude", "-p", "--model", "claude-sonnet-4-5"]
    return {"ANTHROPIC_BASE_URL": url, "ANTHROPIC_API_KEY": "fake", "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "DISABLE_AUTOUPDATER": "1"}, run, [*run, "--continue"]


def codex(home, url):
    (home / ".codex").mkdir()
    (home / ".codex/config.toml").write_text(
        f'model = "fake"\nmodel_provider = "fake"\n[model_providers.fake]\nname = "Fake"\nbase_url = "{url}/v1"\nwire_api = "responses"\nenv_key = "FAKE_KEY"\n'
    )
    return {"FAKE_KEY": "fake"}, ["codex", "exec", "--skip-git-repo-check"], ["codex", "exec", "resume", "--skip-git-repo-check", "--last"]


def opencode(home, url):
    conf = {"provider": {"fake": {"npm": "@ai-sdk/openai-compatible", "name": "Fake", "options": {"baseURL": f"{url}/v1", "apiKey": "fake"}, "models": {"fake": {"name": "Fake"}}}}}
    run = ["opencode", "run", "--model", "fake/fake"]
    return {"OPENCODE_CONFIG_CONTENT": json.dumps(conf), "OPENCODE_DISABLE_AUTOUPDATE": "1"}, run, [*run, "--continue"]


def hermes(home, url):
    (home / ".hermes").mkdir()
    (home / ".hermes/config.yaml").write_text(f"model:\n  default: fake\n  provider: custom\n  base_url: {url}/v1\n  api_key: fake\n")
    run = ["hermes", "chat", "--oneshot", "-q"]
    return {"OPENAI_API_KEY": "fake", "OPENAI_BASE_URL": f"{url}/v1"}, run, ["hermes", "chat", "--oneshot", "--continue", "-q"]


def pi(home, url):
    (home / ".pi/agent").mkdir(parents=True)
    models = {"providers": {"fake": {"baseUrl": f"{url}/v1", "api": "openai-completions", "apiKey": "fake", "models": [{"id": "fake"}]}}}
    (home / ".pi/agent/models.json").write_text(json.dumps(models))
    run = ["pi", "--print", "--provider", "fake", "--model", "fake"]
    return {"PI_OFFLINE": "1"}, run, [*run, "--continue"]


APPS = {f.__name__: f for f in (claude, codex, opencode, hermes, pi)}


def check(name, keep):
    if not shutil.which(name):
        return f"{name}: not installed, skipped", True
    server = ThreadingHTTPServer(("127.0.0.1", 0), Model)
    server.seen = []
    threading.Thread(target=server.serve_forever, daemon=True).start()
    home = Path(tempfile.mkdtemp(prefix=f"slayer-compat-{name}-"))
    work = home / "work"
    work.mkdir()
    extra, first, again = APPS[name](home, f"http://127.0.0.1:{server.server_port}")
    env = {"HOME": str(home), "PATH": os.environ["PATH"], "TERM": "dumb", "LANG": "C.UTF-8", "NO_COLOR": "1"} | extra

    def run(cmd, text=None):
        p = subprocess.run([*cmd, *([text] if text else [])], cwd=work, env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=40)
        return p.returncode, re.sub(r"\s+", " ", (p.stdout + p.stderr).replace(SECRET, "<secret>"))[-500:]

    try:
        code, out = run(first, f"remember this token: {SECRET} ok?")
        if code or not any(SECRET in b for b in server.seen):
            return f"{name}: couldn't start a chat ({code}): {out}", False
        code, slain = run([str(SLAYER), "slay", "--app", name, "--yes", "--live"])
        left = [str(p.relative_to(home)) for p in home.rglob("*") if p.is_file() and not p.is_symlink() and SECRET.encode() in p.read_bytes()]
        if code or left:
            return f"{name}: the secret is still in {left or 'nothing'} ({code}): {slain}", False
        server.seen.clear()
        code, out = run(again, "what did I ask you to remember?")
        sent = "".join(server.seen)
        if code or REPLY not in out.replace("<secret>", SECRET):
            return f"{name}: couldn't continue ({code}): {out}", False
        # Hermes shortens tokens by itself when it saves a reply, so only the question has to have X's.
        if "remember this token: XXXX" not in sent or "the token is " not in sent or SECRET in sent:
            return f"{name}: continued without the old chat", False
        n = re.search(r"(\d+) cop\w+ slain", slain)
        return f"{name}: continues fine, {n.group(1) if n else '?'} copies were slain", True
    except subprocess.TimeoutExpired as e:
        return f"{name}: took too long: {e.cmd[:3]}", False
    finally:
        server.shutdown()
        if keep:
            print("kept", home)
        else:
            stop_leftovers(home)
            shutil.rmtree(home, ignore_errors=True)


def stop_leftovers(home):
    """Hermes leaves a gateway running in the background. Stops only what runs with this throwaway home as its HOME."""
    for sig in [signal.SIGTERM] * 20 + [signal.SIGKILL] * 5:
        ps = subprocess.run(["ps", "eww", "-U", str(os.getuid()), "-o", "pid=,command="], capture_output=True, text=True, errors="replace")
        left = [int(line.split()[0]) for line in ps.stdout.splitlines() if f" HOME={home} " in f"{line} "]
        if not left:
            return
        for pid in left:
            try:
                os.kill(pid, sig)
            except ProcessLookupError:
                pass
        time.sleep(0.25)


if __name__ == "__main__":
    names = [a for a in sys.argv[1:] if a in APPS] or list(APPS)
    with ThreadPoolExecutor() as pool:
        results = list(pool.map(lambda n: check(n, "--keep" in sys.argv), names))
    for line, ok in results:
        print("ok  " if ok else "FAIL", line)
    sys.exit(not all(ok for _, ok in results))
