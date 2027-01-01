"""常驻推理回归测试。仅在临时用户目录内写配置，输入固定测试串。
许可证：GPL-3.0-or-later
"""
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
from contextlib import contextmanager


def studio(exe, env, op, **args):
    data = json.dumps(dict(op=op, **args)).encode()
    proc = subprocess.run([exe, "--studio"], input=data, capture_output=True,
                          env=env, check=True, timeout=60)
    return json.loads(proc.stdout)


@contextmanager
def session(exe, env):
    with subprocess.Popen([exe], env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as child:
        assert child.stdout.read(4) == b"OTS1"
        try:
            yield child
        finally:
            child.stdin.close()
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
                raise


def send(child, keys):
    for key in keys:
        child.stdin.write(bytes([key]))
        child.stdin.flush()
        size, = struct.unpack("<H", child.stdout.read(2))
        data = child.stdout.read(size)
        length, = struct.unpack_from("<H", data, 1)
        text = data[3:3 + length * 2].decode("utf-16-le")
    return text


def test(exe, profile, extra):
    assert exe.with_name("model.omp").is_dir(), "需要安装目录中的展开模型"
    env = dict(os.environ, LOCALAPPDATA=profile)
    state = studio(exe, env, "read")
    prefs = state["prefs"]
    prefs["phrases"] = [dict(id="test", code="nihao", text="初始短语",
                             enabled=True, weight=100, scheme_filter="all")]
    studio(exe, env, "save", prefs=prefs)
    with session(exe, env) as a, session(exe, env) as b:
        send(a, b"ni")
        prefs["phrases"][0]["text"] = "更新短语"
        studio(exe, env, "save", prefs=prefs)
        assert send(b, b"nihao ") == "更新短语"
        assert send(a, b"hao ") == "初始短语"
        assert send(a, b"nihao ") == "更新短语"
        if extra:
            other = studio(exe, env, "import", source=str(Path(extra).resolve()))
            assert len(other["models"]) == 2
            target = next(m["id"] for m in other["models"] if not m["active"])
            send(a, b"ni")
            for model in (target, state["active_model_id"]):
                changed = studio(exe, env, "switch", id=model)
                assert changed["active_model_id"] == model
                assert send(b, b"nihao ") == "更新短语"
            assert send(a, b"hao ") == "更新短语"


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as root:
        test(Path(sys.argv[1]).resolve(), root, sys.argv[2] if len(sys.argv) > 2 else None)
    print("OK")
