"""Compare the generated server with the checked-in Spring Boot reference."""
import json
import os
import re
import shutil
import subprocess
import tempfile
import time
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
PROJECT = ROOT / "examples/spring-http"
FRONTEND = ROOT / "frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar"
REPOSITORY = Path(os.environ.get("J2R_MAVEN_REPOSITORY", Path.home() / ".m2/repository"))
BUILD = ROOT / "build"
ENV = os.environ.copy()
ENV["JDK_JAVA_OPTIONS"] = (
    f'{ENV.get("JDK_JAVA_OPTIONS", "")} -Dmaven.repo.local="{REPOSITORY}"'
).strip()
TIMESTAMP = re.compile(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}\+00:00")


def java_classpath(project):
    jars = []
    for line in (project / "j2r-maven.lock").read_text().splitlines()[1:]:
        scope, coordinate, _ = line.split()
        if scope == "provided":
            continue
        group, artifact, version = coordinate.split(":")
        jars.append(REPOSITORY / group.replace(".", "/") / artifact / version / f"{artifact}-{version}.jar")
    return os.pathsep.join(map(str, jars))


def build(project, output, **kwargs):
    return subprocess.run(
        ["cargo", "run", "--locked", "-p", "j2r", "--", "build", project, output, FRONTEND],
        cwd=ROOT, env=ENV, **kwargs,
    )


def port(process, log, pattern):
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline and process.poll() is None:
        if match := re.search(pattern, log.read_text(errors="replace")):
            return int(match[1])
        time.sleep(0.1)
    raise AssertionError(f"Server did not start:\n{log.read_text()}")


def request(port_number, path, method="GET", body=None, content_type=None):
    headers = {"Accept": "application/json"}
    if content_type is not None:
        headers["Content-Type"] = content_type
    if isinstance(body, str):
        body = body.encode("utf-8")
    req = Request(f"http://127.0.0.1:{port_number}{path}", headers=headers, data=body, method=method)
    try:
        response = urlopen(req, timeout=5)
    except HTTPError as error:
        response = error
    with response:
        return response.status, response.headers.get("Content-Type"), response.read()


def normalized_error(body):
    error = json.loads(body)
    timestamp = error.pop("timestamp")
    assert TIMESTAMP.fullmatch(timestamp), timestamp
    return error


def compare(java_port, native_port, cases):
    for case in cases:
        if len(case) == 3:
            path, status, expected = case
            method, body, content_type = "GET", None, None
        else:
            method, path, body, content_type, status, expected = case
        java_status, java_type, java_body = request(java_port, path, method, body, content_type)
        native_status, native_type, native_body = request(native_port, path, method, body, content_type)
        assert java_status == native_status == status, (path, java_status, native_status)
        assert java_type == native_type == "application/json", (path, java_type, native_type)
        if status == 200:
            if isinstance(expected, dict):
                assert json.loads(java_body) == json.loads(native_body) == expected, (path, java_body, native_body)
            else:
                assert java_body == native_body == str(expected).encode(), (path, java_body, native_body)
        else:
            assert normalized_error(java_body) == normalized_error(native_body) == {
                "status": status,
                "error": expected,
                "path": path.split("?", 1)[0],
            }, (path, java_body, native_body)
        print(f"PASS {method} {path} ({status})", flush=True)


def run_case(project, work, cases):
    work.mkdir()
    output, classes = work / "output", work / "classes"
    classpath = java_classpath(project)
    subprocess.run(
        ["javac", "--release", "21", "-cp", classpath, "-d", classes,
         *sorted(project.glob("src/main/java/**/*.java"))],
        check=True,
    )
    build(project, output, check=True)
    java_log, native_log = work / "java.log", work / "native.log"
    with java_log.open("wb") as java_out, native_log.open("wb") as native_out:
        java = subprocess.Popen(
            ["java", "-cp", f"{classes}{os.pathsep}{classpath}", "pilot.PriceApplication",
             "--server.address=127.0.0.1", "--server.port=0"],
            stdout=java_out, stderr=subprocess.STDOUT,
        )
        native = None
        try:
            native = subprocess.Popen(
                [output / "release/j2r-native"],
                env={"J2R_ADDR": "127.0.0.1:0"},
                stdout=native_out, stderr=subprocess.STDOUT,
            )
            java_port = port(java, java_log, r"Tomcat started on port (\d+)")
            native_port = port(native, native_log, r"Listening on 127\.0\.0\.1:(\d+)")
            compare(java_port, native_port, cases)
        finally:
            for process in (native, java):
                if process is not None and process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()


def main():
    BUILD.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=BUILD, prefix="spring-http-test.") as directory:
        work = Path(directory)
        run_case(PROJECT, work / "original", [
            ("/prices/4", 200, 5),
            ("/prices/-2147483648", 200, -2147483647),
            ("/prices/2147483647", 200, -2147483648),
            ("/prices/2147483648", 400, "Bad Request"),
            ("/prices/-2147483649", 400, "Bad Request"),
            ("/prices/not-a-number", 400, "Bad Request"),
            ("/prices/%2B7?filter=abc", 200, 8),
            ("/prices/0x10", 200, 17),
            ("/prices/1%202", 200, 13),
            ("/prices/011", 200, 12),
            ("/prices/4/", 404, "Not Found"),
            ("/missing", 404, "Not Found"),
        ])

        edited = work / "edited"
        shutil.copytree(PROJECT, edited, ignore=shutil.ignore_patterns("target"))
        controller = edited / "src/main/java/pilot/PriceController.java"
        original = controller.read_text()
        controller.write_text(original.replace("/prices/{id}", "/costs/{id}").replace("id + 1", "id - 2"))
        run_case(edited, work / "changed", [
            ("/costs/4", 200, 2),
            ("/prices/4", 404, "Not Found"),
        ])

        controller.write_text(original.replace('@PathVariable("id")', '@PathVariable("other")'))
        rejected = work / "rejected"
        result = build(edited, rejected, capture_output=True, text=True)
        assert result.returncode != 0, "Expected unsupported controller to block the build"
        assert re.search(r"J2R-E201 src/main/java/pilot/PriceController\.java:\d+:\d+ "
                         r"expected int @PathVariable matching the route placeholder", result.stderr), result.stderr
        assert not (rejected / "release").exists()
        print("PASS build rejection for mismatched @PathVariable")


if __name__ == "__main__":
    main()
