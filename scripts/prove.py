"""Exercise both built clients, and retain screenshots and decoded PTY frames."""

import fcntl
import json
import os
import pty
import select
import signal
import struct
import subprocess
import tempfile
import termios
import threading
import time
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pyte
from PIL import Image, ImageDraw, ImageFont
from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "work/proofs"
BIN = ROOT / "target/release/sudoku"
SEED = "42"


def command(*args):
    return subprocess.check_output([BIN, *args], text=True).strip()


class Terminal:
    def __init__(self, columns, rows, data, *options):
        self.master, self.slave = pty.openpty()
        self.original = termios.tcgetattr(self.slave)
        self.screen = pyte.Screen(columns, rows)
        self.stream = pyte.ByteStream(self.screen)
        self.raw = bytearray()
        self.dimensions(columns, rows)
        env = {**os.environ, "TERM": "xterm-256color", "COLORTERM": "truecolor", "XDG_DATA_HOME": str(data)}
        env.pop("NO_COLOR", None)
        self.process = subprocess.Popen(
            [BIN, "--seed", SEED, *options], stdin=self.slave, stdout=self.slave, stderr=self.slave,
            env=env,
        )

    def dimensions(self, columns, rows):
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))

    def drain(self, duration=0.16):
        deadline = time.monotonic() + duration
        captured = bytearray()
        while (remaining := deadline - time.monotonic()) > 0:
            if select.select([self.master], [], [], remaining)[0]:
                part = os.read(self.master, 65536)
                self.stream.feed(part)
                captured.extend(part)
        self.raw.extend(captured)
        return bytes(captured)

    def send(self, keys):
        os.write(self.master, keys)
        return self.drain()

    def resize(self, columns, rows):
        self.dimensions(columns, rows)
        self.screen.resize(rows, columns)
        self.process.send_signal(signal.SIGWINCH)
        self.drain()

    def text(self):
        return "\n".join(self.screen.display)

    def capture(self, name):
        (OUT / f"{name}.txt").write_text("\n".join(line.rstrip() for line in self.screen.display).rstrip() + "\n")
        normal, bold = (ImageFont.truetype(f"DejaVuSansMono{weight}.ttf", 15) for weight in ("", "-Bold"))
        cw, ch = 9, 17
        image = Image.new("RGB", (self.screen.columns * cw, self.screen.lines * ch), "#101b23")
        draw = ImageDraw.Draw(image)
        colors = {"default": "#101b23", "white": "#e8f1f0", "black": "#101b23"}
        for row in range(self.screen.lines):
            for col in range(self.screen.columns):
                cell = self.screen.buffer[row][col]
                x, y = col * cw, row * ch
                background = colors.get(cell.bg, f"#{cell.bg}")
                foreground = "#e8f1f0" if cell.fg == "default" else colors.get(cell.fg, f"#{cell.fg}")
                draw.rectangle((x, y, x + cw - 1, y + ch - 1), fill=background)
                if cell.data.strip():
                    draw.text((x, y - 1), cell.data, font=bold if cell.bold else normal, fill=foreground)
        image.save(OUT / f"{name}.png")

    def close(self):
        if self.process.poll() is None:
            self.process.terminate()
            self.process.wait(timeout=5)
        os.close(self.master)
        os.close(self.slave)


def terminal_proof(puzzle, solution, data):
    terminal = Terminal(110, 47, data)
    try:
        terminal.drain()
        assert "SUDOKU" in terminal.text()
        assert "Seed 42" in terminal.text()
        assert "\x1b[?1049h" in terminal.raw.decode()
        initial = terminal.text()
        assert "34 of 81 cells filled" in initial
        terminal.capture("terminal-wide")
        terminal.send(b"a")
        assert terminal.text() != initial
        terminal.send(b"p")
        assert "[ NOTES ]" in terminal.text()
        assert terminal.screen.buffer[6][8].bg != "default"
        terminal.capture("terminal-notes")
        update = terminal.send(b"p")
        assert b"\x1b[2J" not in update and len(update) < 400, len(update)
        initial_cursor = puzzle.index(".")
        digit = solution[initial_cursor].encode()
        terminal.send(digit)
        assert "35 of 81 cells filled" in terminal.text()
        terminal.send(b"u")
        assert "34 of 81 cells filled" in terminal.text()
        terminal.send(b"y")
        assert "35 of 81 cells filled" in terminal.text()
        terminal.send(b"u")
        terminal.send(b"i")
        assert "1 hints used" in terminal.text() and "single" in terminal.text().lower()
        terminal.capture("terminal-hint")
        terminal.send(b"?")
        assert "CONTROLS" in terminal.text()
        terminal.send(b"\x1b")
        terminal.resize(42, 22)
        assert "SUDOKU" in terminal.text()
        assert terminal.text().count("┏") == terminal.text().count("┛") == 1
        terminal.capture("terminal-compact")
        terminal.resize(110, 47)
        assert "SESSION" in terminal.text()
        # SGR mouse coordinates are one-based. Locate the grid on the decoded screen.
        lines = terminal.screen.display
        top = next(i for i, line in enumerate(lines) if "┏" in line)
        left = lines[top].index("┏")
        terminal.send(f"\x1b[<2;{left + 2};{top + 2}M".encode())
        assert "[ NOTES ]" in terminal.text()
        terminal.send(b"r")
        for index, value in enumerate(puzzle):
            if value != ".":
                continue
            row, col = divmod(index, 9)
            x, y = left + 2 + 7 * col, top + 2 + 4 * row
            terminal.send(f"\x1b[<0;{x};{y}M{solution[index]}".encode())
        assert "PUZZLE SOLVED" in terminal.text()
        terminal.send(b"s")
        assert "RANKINGS" in terminal.text()
        assert "H0 E0" in terminal.text()
        terminal.send(b"q")
        assert terminal.process.wait(timeout=3) == 0
        terminal.drain()
        assert b"\x1b[?1049l" in terminal.raw and b"\x1b[?25h" in terminal.raw
        assert b"\x1b[?1006l" in terminal.raw
        assert termios.tcgetattr(terminal.slave) == terminal.original
        saved = json.loads((data / "sudoku/scores.json").read_text())
        assert len(saved["entries"]) == 1 and saved["entries"][0]["scope"] == "classic"
    finally:
        terminal.close()


def read_board(page):
    return "".join(page.get_by_role("gridcell").evaluate_all(
        "cells => cells.map(cell => cell.classList.contains('given') ? cell.firstChild.textContent : '.')"
    ))


def browser_proof(url, puzzle, solution):
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        page = browser.new_page(viewport={"width": 1440, "height": 900}, device_scale_factor=1)
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.goto(f"{url}/?seed={SEED}")
        expect(page.get_by_role("gridcell")).to_have_count(81)
        expect(page.locator("#board")).to_have_attribute("aria-busy", "false")
        assert read_board(page) == puzzle
        page.screenshot(path=OUT / "web-desktop.png", full_page=True)
        index = puzzle.index(".")
        target = page.get_by_role("gridcell").nth(index)
        target.click()
        page.keyboard.press("p")
        page.keyboard.press(solution[index])
        expect(target).to_have_accessible_name(f"Row {index // 9 + 1}, column {index % 9 + 1}, notes {solution[index]}")
        page.get_by_role("button", name="Candidates").click()
        page.screenshot(path=OUT / "web-candidates.png", full_page=True)
        page.keyboard.press("p")
        wrong = str(int(solution[index]) % 9 + 1)
        page.keyboard.press(wrong)
        expect(target).to_have_class("cell selected conflict")
        page.get_by_role("button", name="Undo", exact=True).click()
        expect(target).not_to_have_class("cell selected conflict")
        page.reload()
        page.get_by_role("button", name="Redo", exact=True).click()
        expect(target).to_have_class("cell selected conflict")
        page.get_by_role("button", name="Erase", exact=True).click()
        page.get_by_role("button", name="Logical hint").click()
        expect(page.locator("#status")).to_contain_text("single")
        page.screenshot(path=OUT / "web-hint.png", full_page=True)
        page.get_by_role("button", name="Replay seed").click()
        for index, value in enumerate(puzzle):
            if value == ".":
                page.get_by_role("gridcell").nth(index).click()
                page.keyboard.press(solution[index])
        expect(page.locator("#session-title")).to_have_text("Puzzle solved")
        page.get_by_role("button", name="Rankings", exact=True).click()
        expect(page.get_by_role("table").locator("tbody tr")).to_have_count(1)
        page.get_by_role("button", name="Close rankings").click()
        page.get_by_role("button", name="Settings").click()
        expect(page.get_by_role("dialog")).to_be_visible()
        page.locator("#rules-json").fill('{"unknown":true}')
        page.get_by_role("button", name="Apply settings").click()
        expect(page.locator("#config-error")).to_contain_text("unknown field")
        page.get_by_label("Variant").select_option("diagonals")
        page.get_by_label("Palette").select_option("night")
        page.locator("#theme-json").fill('{"accent":"#9be4d9"}')
        page.locator("#rules-json").fill('{"diagonals":true,"hints":false}')
        page.get_by_label("Seed Leave blank for a random seed").fill(SEED)
        page.screenshot(path=OUT / "web-settings.png", full_page=True)
        page.get_by_role("button", name="Apply settings").click()
        expect(page.locator("#variant")).to_contain_text("Diagonal")
        expect(page.locator("html")).to_have_attribute("data-palette", "night")
        expect(page.get_by_role("button", name="Logical hint")).to_be_disabled()
        page.reload()
        expect(page.locator("#variant")).to_contain_text("Diagonal")
        assert page.locator("html").evaluate("el => el.style.getPropertyValue('--accent')") == "#9be4d9"
        with tempfile.TemporaryDirectory() as work:
            rules = Path(work) / "rules.json"
            rules.write_text('{"diagonals":true,"hints":false}')
            assert read_board(page) == command("generate", "--seed", SEED, "--rules", str(rules))
        page.get_by_role("button", name="Rankings", exact=True).click()
        expect(page.locator("#score-list")).to_contain_text("Finish a puzzle with these rules")
        page.get_by_role("button", name="Close rankings").click()
        page.screenshot(path=OUT / "web-night.png", full_page=True)
        assert not errors, errors

        mobile = browser.new_page(viewport={"width": 390, "height": 844}, is_mobile=True, has_touch=True, device_scale_factor=2)
        mobile.goto(f"{url}/?seed={SEED}")
        expect(mobile.get_by_role("gridcell")).to_have_count(81)
        expect(mobile.locator("#board")).to_have_attribute("aria-busy", "false")
        mobile.get_by_role("button", name="Notes", exact=True).tap()
        mobile.locator("#pad button").first.tap()
        expect(mobile.locator(".cell.selected")).to_contain_text("1")
        assert mobile.evaluate("document.documentElement.scrollWidth === innerWidth")
        mobile.screenshot(path=OUT / "web-mobile.png", full_page=True)
        browser.close()


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    puzzle = command("generate", "--seed", SEED)
    solution = command("solve", puzzle)
    with tempfile.TemporaryDirectory() as data:
        terminal_proof(puzzle, solution, Path(data))
        light = Terminal(92, 38, Path(data), "--light")
        try:
            light.drain()
            assert "SUDOKU" in light.text()
            assert light.screen.buffer[0][0].bg == "f1f0eb"
            light.capture("terminal-light")
            light.send(b"\x03")
            assert light.process.wait(timeout=3) == 0
            assert termios.tcgetattr(light.slave) == light.original
        finally:
            light.close()
    print("PTY: keyboard, mouse, notes, undo/redo, hints, resize, differential output, solve, scores, restoration")
    handler = partial(QuietHandler, directory=ROOT / "web")
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            browser_proof(f"http://127.0.0.1:{server.server_port}", puzzle, solution)
        finally:
            server.shutdown()
            worker.join()
    print("Chromium: native/Wasm parity, keyboard, touch, candidates, conflicts, persistence, solve, custom rules, themes, rankings")
