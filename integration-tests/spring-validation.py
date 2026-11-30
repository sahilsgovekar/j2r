"""Compare Jakarta request validation with the pinned Spring Boot reference."""
import hashlib
import importlib.util
import json
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

spec = importlib.util.spec_from_file_location("spring_http", Path(__file__).with_name("spring-http.py"))
http = importlib.util.module_from_spec(spec)
spec.loader.exec_module(http)
PROJECT = http.ROOT / "examples/spring-validation"


def post(body, status=200, expected=None, path="/prices/calculate", content_type="application/json"):
    if not isinstance(body, str) and body is not None:
        body = json.dumps(body)
    return "POST", path, body, content_type, status, expected or {"id": 1, "price": 1}


def verify_dependencies(work):
    reference = work / "maven-classpath"
    subprocess.run([
        "mvn", "-B", "-f", PROJECT / "pom.xml", f"-Dmaven.repo.local={http.REPOSITORY}",
        "org.apache.maven.plugins:maven-dependency-plugin:3.8.1:build-classpath",
        "-DincludeScope=runtime", f"-Dmdep.outputFile={reference}",
    ], check=True)
    candidate = work / "candidate.lock"
    subprocess.run(["java", "-jar", http.FRONTEND, "resolve", "--project", PROJECT, "--output", candidate],
                   env=http.ENV, check=True)
    assert candidate.read_bytes() == (PROJECT / "j2r-maven.lock").read_bytes()
    actual = [line.split(" ", 1)[1] for line in candidate.read_text().splitlines()[1:]
              if not line.startswith("provided ")]
    expected = []
    for entry in reference.read_text().strip().split(os.pathsep):
        jar = Path(entry)
        parts = jar.relative_to(http.REPOSITORY).parts
        coordinate = f'{".".join(parts[:-3])}:{parts[-3]}:{parts[-2]}'
        expected.append(f"{coordinate} {hashlib.sha256(jar.read_bytes()).hexdigest()}")
    assert actual == expected, "Ordered validation classpath differs from Maven"
    print(f"PASS locked validation classpath matches Maven ({len(actual)} JARs)", flush=True)


def rejected(project, output, message):
    result = http.build(project, output, capture_output=True, text=True)
    assert result.returncode != 0, "Expected unsupported validation syntax to block the build"
    assert re.search(rf"J2R-E404 src/main/java/pilot/PriceRequest\.java:\d+:\d+ .*{message}",
                     result.stderr), result.stderr
    assert not (output / "frontend/application.ir.pb").exists()
    assert not (output / "release").exists()
    print(f"PASS rejection J2R-E404 ({message})", flush=True)


def main():
    http.BUILD.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=http.BUILD, prefix="spring-validation-test.") as directory:
        work = Path(directory)
        verify_dependencies(work)
        http.run_case(PROJECT, work / "original", [
            ("/prices/-1", 200, {"id": -1, "price": 0}),
            post({"id": 4, "subtotal": 10, "fee": 2}, expected={"id": 4, "price": 13}),
            post({"id": 1, "subtotal": 0, "fee": 0}),
            post({"id": 1, "subtotal": 1000, "fee": 100}, expected={"id": 1, "price": 1101}),
            post({"id": 2147483647}, expected={"id": 2147483647, "price": 1}),
            *[post(body, 400, "Bad Request") for body in [
                {"id": 0}, {"id": -1}, {"id": -2147483648}, {},
                {"id": None}, {"id": ""}, {"id": "null"}, {"id": " "},
                {"id": 1, "subtotal": -1}, {"id": 1, "subtotal": 1001},
                {"id": 1, "fee": -1}, {"id": 1, "fee": 101},
                {"id": 0, "subtotal": -1, "fee": 101},
                {"id": 0.9}, {"id": 1, "fee": 101.9},
                {"id": True}, {"id": 2147483648}, "null", '{"id":', "",
                '{"id":4,"id":0}', {"id": 1, "subtotal": "1000.0"},
            ]],
            post({"id": 1}),
            post({"id": "1", "subtotal": None, "fee": "  "}),
            post({"id": "1", "subtotal": "1000", "fee": "100"}, expected={"id": 1, "price": 1101}),
            post({"id": 1.9, "subtotal": 1000.9, "fee": 100.9}, expected={"id": 1, "price": 1101}),
            post({"id": 1, "subtotal": -0.9}),
            post('{"id":0,"id":4,"subtotal":10}', expected={"id": 4, "price": 11}),
            post({}, expected={"id": 0, "price": 1}, path="/prices/raw"),
            post({"id": None}, expected={"id": 0, "price": 1}, path="/prices/raw"),
            post({"id": 0, "subtotal": -1, "fee": 101}, expected={"id": 0, "price": 101}, path="/prices/raw"),
            post({"id": 1, "subtotal": 2147483647}, expected={"id": 1, "price": -2147483648}, path="/prices/raw"),
            post({"id": True}, 400, "Bad Request", path="/prices/raw"),
            post({}, 415, "Unsupported Media Type", content_type="text/plain"),
            post({}, 404, "Not Found", path="/unknown"),
            post({}, 405, "Method Not Allowed", path="/prices/4"),
        ])

        edited = work / "edited"
        shutil.copytree(PROJECT, edited, ignore=shutil.ignore_patterns("target"))
        sources = edited / "src/main/java/pilot"
        request = sources / "PriceRequest.java"
        request_original = request.read_text()
        controller = sources / "PriceController.java"
        controller_original = controller.read_text()
        request.write_text("""package pilot;
import jakarta.validation.constraints.Min;
import jakarta.validation.constraints.Max;
import jakarta.validation.constraints.Positive;
public record PriceRequest(
    @Min(-5) @Max(2) int fee,
    @Min(value = 1L << 2) @Max(value = 12) int base,
    @Positive int id
) {}
""")
        # Swap the activation and reorder the record to catch route/name assumptions.
        controller.write_text(controller_original.replace("@Valid ", "")
                              .replace("raw(@RequestBody", "raw(@Valid() @RequestBody")
                              .replace("/prices/calculate", "/costs/estimate")
                              .replace("request.subtotal()", "request.base()"))
        http.run_case(edited, work / "changed", [
            post({"id": 4, "base": 4, "fee": -5}, expected={"id": 4, "price": 0}, path="/prices/raw"),
            post({"id": 4, "base": 12, "fee": 2}, expected={"id": 4, "price": 15}, path="/prices/raw"),
            *[post(body, 400, "Bad Request", path="/prices/raw") for body in [
                {"id": 1, "base": 3}, {"id": 1, "base": 13},
                {"id": 1, "base": 4, "fee": -6}, {"id": 1, "base": 4, "fee": 3}, {},
            ]],
            post({}, expected={"id": 0, "price": 1}, path="/costs/estimate"),
        ])

        controller.write_text(controller_original)
        wide = request_original.replace("@Min(0) @Max(1000)",
            "@Min(Long.MIN_VALUE) @Max(Long.MAX_VALUE)").replace("@Min(value = 0) @Max(value = 100)",
            "@Min(-2147483649L) @Max(2147483648L)")
        request.write_text(wide)
        http.run_case(edited, work / "wide-bounds", [
            post({"id": 1, "subtotal": -2147483648}, expected={"id": 1, "price": -2147483647}),
            post({"id": 1, "subtotal": 2147483647}, expected={"id": 1, "price": -2147483648}),
            post({"id": 1, "fee": -2147483648}, expected={"id": 1, "price": -2147483647}),
            post({"id": 1, "fee": 2147483647}, expected={"id": 1, "price": -2147483648}),
        ])
        request.write_text(wide.replace("@Min(Long.MIN_VALUE) @Max(Long.MAX_VALUE)",
                                       "@Min(Long.MAX_VALUE) @Max(Long.MIN_VALUE)"))
        http.run_case(edited, work / "impossible-bounds", [
            post({"id": 1}, 400, "Bad Request"),
            post({"id": 1, "subtotal": 2147483647}, 400, "Bad Request"),
            post({"id": 1}, path="/prices/raw"),
        ])

        request.write_text(request_original.replace("@Max(1000)", '@Max(value = 1000, message = "too large")'))
        rejected(edited, work / "custom-message", "default attributes")
        request.write_text(request_original.replace("@Min(0)", "@Min(value = 0, groups = {})"))
        rejected(edited, work / "groups", "default attributes")
        request.write_text(request_original.replace("import jakarta.validation.constraints.Min;",
            "import jakarta.validation.constraints.Min;\nimport jakarta.validation.constraints.Negative;")
            .replace("@Positive int id", "@Negative int id"))
        rejected(edited, work / "unsupported-constraint", "unsupported request constraint")
        request.write_text(request_original.replace("@Min(0)", "@Min.List({@Min(0), @Min(1)})"))
        rejected(edited, work / "constraint-container", "unsupported request constraint")

        # Constraints remain metadata when every route omits @Valid.
        request.write_text(request_original)
        controller.write_text(controller_original.replace("@Valid ", ""))
        http.run_case(edited, work / "no-valid", [
            post({}, expected={"id": 0, "price": 1}),
            post({"id": -1, "subtotal": -2, "fee": -3}, expected={"id": -1, "price": -4}),
        ])


if __name__ == "__main__":
    main()
