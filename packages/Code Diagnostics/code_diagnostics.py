"""Local on-save diagnostics for Sublime Text 4; no network or background polling."""
import os
import re
import shutil
import subprocess
import threading
import sublime
import sublime_plugin

SETTINGS = "Code Diagnostics.sublime-settings"
PATTERN = re.compile(r"^(.+?)\((\d+),(\d+)\):\s*(error|warning|info)\s+([^:]+):\s*(.*)$", re.I)
REGION_KEY = "code_diagnostics.issues"
_lock = threading.Lock()
_versions = {}


def run_check(view):
    path = view.file_name()
    if not path or not os.path.isfile(path):
        return
    ext = os.path.splitext(path)[1].lower()
    settings = sublime.load_settings(SETTINGS)
    if not settings.get("enabled", True) or not settings.get("analyze_on_save", True):
        return
    if ext not in (".ps1", ".psm1", ".psd1", ".cs"):
        return
    if ext == ".cs" and not settings.get("csharp_enabled", True):
        return
    if ext != ".cs" and not settings.get("powershell_enabled", True):
        return
    runner = shutil.which("pwsh") or (shutil.which("powershell") if os.name == "nt" else None)
    script = ("CSharp Language/scripts/sublime-dotnet-check.ps1" if ext == ".cs"
              else "PowerShell Language/scripts/Invoke-SublimePSScriptAnalyzer.ps1")
    script_path = os.path.join(sublime.packages_path(), *script.split('/'))
    if not runner:
        output = "%s(1,1): error TOOL0001: PowerShell 7 (pwsh) is required for diagnostics." % path
        show_results(view, path, output)
        return
    with _lock:
        _versions[path] = _versions.get(path, 0) + 1
        version = _versions[path]
    view_id = view.id()

    def worker():
        try:
            result = subprocess.run([runner, "-NoProfile", "-File", script_path, path],
                                    capture_output=True, text=True, timeout=int(settings.get("timeout_seconds", 120)),
                                    creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            output = (result.stdout + "\n" + result.stderr).strip()
        except (OSError, subprocess.TimeoutExpired) as exc:
            output = "%s(1,1): error TOOL0002: %s" % (path, str(exc))
        def apply():
            with _lock:
                if _versions.get(path) != version:
                    return
            current = sublime.View(view_id)
            if current and current.is_valid() and current.file_name() == path:
                show_results(current, path, output)
        sublime.set_timeout(apply, 0)
    threading.Thread(target=worker, daemon=True).start()


def show_results(view, path, output):
    matches = []
    for line in output.splitlines():
        m = PATTERN.match(line.strip())
        if m and os.path.normcase(os.path.abspath(m.group(1))) == os.path.normcase(os.path.abspath(path)):
            matches.append(m)
    regions = [view.line(view.text_point(max(0, int(m.group(2))-1), max(0, int(m.group(3))-1))) for m in matches]
    view.erase_regions(REGION_KEY)
    if regions:
        view.add_regions(REGION_KEY, regions, "invalid", "dot", sublime.DRAW_NO_FILL | sublime.DRAW_NO_OUTLINE)
    if matches or "error TOOL" in output:
        window = view.window()
        if window:
            panel = window.create_output_panel("code_diagnostics")
            panel.run_command("append", {"characters": output + "\n", "force": True, "scroll_to_end": True})
            panel.settings().set("result_file_regex", r"^(.+?)\((\d+),(\d+)\):")
            panel.settings().set("result_base_dir", os.path.dirname(path))
            if sublime.load_settings(SETTINGS).get("show_panel_on_issues", True):
                window.run_command("show_panel", {"panel": "output.code_diagnostics"})
    sublime.status_message("Code diagnostics: %d issue(s) in %s" % (len(matches), os.path.basename(path)))


class CodeDiagnosticsListener(sublime_plugin.EventListener):
    def on_post_save_async(self, view):
        run_check(view)


class CodeDiagnosticsAnalyzeCommand(sublime_plugin.TextCommand):
    def run(self, edit):
        run_check(self.view)


class CodeDiagnosticsClearCommand(sublime_plugin.TextCommand):
    def run(self, edit):
        self.view.erase_regions(REGION_KEY)
