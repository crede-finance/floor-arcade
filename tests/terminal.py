"""Exercise both games with and without a controlling terminal on macOS."""
import fcntl
import os
from pathlib import Path
import pty
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time
import unittest


def take_terminal():
    fcntl.ioctl(0, termios.TIOCSCTTY, 0)


def check_exit(executable, save, action, game_name):
    master, slave = pty.openpty()
    try:
        # A session owner receives SIGHUP. A process using only the file
        # descriptors has to notice the closed terminal on its own.
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 32, 120, 0, 0))
        game = subprocess.Popen(
            [executable, "--mute", "--save", str(Path(save) / "profile.json"), *game_name],
            stdin=slave,
            stdout=slave,
            stderr=slave,
            env={**os.environ, "TERM": "xterm-256color"},
            start_new_session=True,
            preexec_fn=None if action == "non-controlling PTY hangup" else take_terminal,
        )
    except BaseException:
        os.close(master)
        raise
    finally:
        os.close(slave)

    output = bytearray()

    def wait_for(condition, message, timeout=2):
        deadline = time.monotonic() + timeout
        while not condition():
            if time.monotonic() >= deadline:
                raise AssertionError(message)
            if master >= 0 and select.select([master], [], [], 0.01)[0]:
                data = os.read(master, 65536)
                if data:
                    output.extend(data)
                    continue
            time.sleep(0.005)

    def frame(marker):
        # Drain the full frame before hanging up. A partial write would test
        # a broken output stream instead of the blocked input reader.
        wait_for(
            lambda: marker in output.lower() and output.endswith(b"\x1b[0m"),
            f"missing completed frame with {marker!r}",
            timeout=5,
        )
        output.clear()

    try:
        frame(b"sim")
        if action.startswith("Ctrl-C"):
            os.write(master, b"\x03")
            frame(b"stay")

        if action.endswith("hangup"):
            os.close(master)
            master = -1
        elif action == "SIGINT":
            game.send_signal(signal.SIGINT)
        else:
            os.write(master, b"\x03" if action == "Ctrl-C twice" else b"\r")

        wait_for(lambda: game.poll() is not None, "game still running after shutdown")
        if game.returncode != 0:
            raise AssertionError(f"game exited with status {game.returncode}")
        if master >= 0:
            wait_for(
                lambda: b"\x1b[?1049l" in output and b"\x1b[?25h" in output,
                "screen or cursor not restored",
            )
            flags = termios.tcgetattr(master)[3]
            if not (flags & termios.ICANON and flags & termios.ECHO):
                raise AssertionError("terminal left in raw mode")
    finally:
        if master >= 0:
            os.close(master)
        if game.poll() is None:
            game.kill()
            game.wait(timeout=2)


class TerminalTest(unittest.TestCase):
    def test_shutdown(self):
        actions = [
            "Ctrl-C then Enter",
            "Ctrl-C twice",
            "SIGINT",
            "hangup",
            "Ctrl-C then hangup",
            "non-controlling PTY hangup",
        ]
        for binary, game_name in zip(binaries, [["--still", "--practice"], ["--practice"]]):
            for action in actions:
                with self.subTest(game=Path(binary).name, action=action):
                    with tempfile.TemporaryDirectory() as tmp:
                        check_exit(binary, tmp, action, game_name)


if __name__ == "__main__":
    binaries = sys.argv[1:]
    if len(binaries) != 2:
        sys.exit("Pass paths to both games.")
    unittest.main(argv=sys.argv[:1])
