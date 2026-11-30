"""Compare JSON request binding and route composition with Spring Boot."""
import importlib.util
import json
import re
import shutil
import tempfile
from pathlib import Path

spec = importlib.util.spec_from_file_location("spring_http", Path(__file__).with_name("spring-http.py"))
http = importlib.util.module_from_spec(spec)
spec.loader.exec_module(http)
PROJECT = http.ROOT / "examples/spring-json-routes"


def post(body, status=200, expected=None, path="/prices/calculate", content_type="application/json"):
    if not isinstance(body, str) and body is not None:
        body = json.dumps(body)
    if expected is None:
        expected = {"id": 0, "price": 1}
    return "POST", path, body, content_type, status, expected


def rejected(project, output, code, message):
    result = http.build(project, output, capture_output=True, text=True)
    assert result.returncode != 0, "Expected unsupported source to block the build"
    assert re.search(rf"{code} src/main/java/pilot/\w+\.java:\d+:\d+ .*{message}", result.stderr), result.stderr
    assert not (output / "frontend/application.ir.pb").exists()
    assert not (output / "release").exists()
    print(f"PASS rejection {code} ({message})", flush=True)


def main():
    http.BUILD.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=http.BUILD, prefix="spring-json-routes-test.") as directory:
        work = Path(directory)
        http.run_case(PROJECT, work / "original", [
            ("/prices/4", 200, {"id": 4, "price": 5}),
            ("/prices/2147483647", 200, {"id": 2147483647, "price": -2147483648}),
            ("/prices/2147483648", 400, "Bad Request"),
            ("/prices/not-a-number", 400, "Bad Request"),
            ("/missing", 404, "Not Found"),
            ("/prices/calculate", 400, "Bad Request"),
            post({"id": 4, "subtotal": 10, "fee": 2}, expected={"id": 4, "price": 13}),
            post({"fee": -2, "subtotal": 10, "id": 4}, expected={"id": 4, "price": 9}),
            post({}),
            post({"id": 4}, expected={"id": 4, "price": 1}),
            post({"id": None, "subtotal": None, "fee": None}),
            post({"extra": {"array": [True, None, 2]}, "subtotal": 2}, expected={"id": 0, "price": 3}),
            post({"id": "+4", "subtotal": " 12 ", "fee": "-2"}, expected={"id": 4, "price": 11}),
            post({"subtotal": "", "fee": "  "}),
            post({"subtotal": "null"}),
            post({"subtotal": 2.9, "fee": -1.9}, expected={"id": 0, "price": 2}),
            post({"subtotal": 2147483647, "fee": 1}, expected={"id": 0, "price": -2147483647}),
            post({"subtotal": -2147483648, "fee": -1}, expected={"id": 0, "price": -2147483648}),
            post({"subtotal": "2147483647"}, expected={"id": 0, "price": -2147483648}),
            post('{"subtotal":1,"subtotal":2}', expected={"id": 0, "price": 3}),
            post('{"id":1} trailing tokens', expected={"id": 1, "price": 1}),
            post({}, content_type="application/json; charset=UTF-8"),
            *[post(body, 400, "Bad Request") for body in [
                {"subtotal": True}, {"subtotal": []}, {"subtotal": {}},
                {"subtotal": "x"}, {"subtotal": "2.0"}, {"subtotal": "0x10"},
                {"subtotal": 2147483648}, {"subtotal": -2147483649},
                {"subtotal": 2147483647.5}, {"subtotal": -2147483648.1},
                {"subtotal": "2147483648"}, '{"subtotal":true,"subtotal":2}',
                "null", "[]", '"string"', "false", '{"id":', '{"id":4,}', "", " ",
            ]],
            post({}, 415, "Unsupported Media Type", content_type="text/plain"),
            post({}, 415, "Unsupported Media Type", content_type=None),
            post({}, 404, "Not Found", path="/missing"),
            post({}, 405, "Method Not Allowed", path="/prices/4"),
        ])

        edited = work / "edited"
        shutil.copytree(PROJECT, edited, ignore=shutil.ignore_patterns("target"))
        sources = edited / "src/main/java/pilot"
        controller = sources / "PriceController.java"
        controller_original = controller.read_text()
        request = sources / "PriceRequest.java"
        request_original = request.read_text()
        response = sources / "PriceResponse.java"
        response_original = response.read_text()
        service = sources / "PricingService.java"
        service_original = service.read_text()
        service.write_text(service_original.replace("id + 1", "id - 2"))
        request.write_text(request_original.replace("int id, int subtotal, int fee", "int fee, int base, int id"))
        response.write_text(response_original.replace("int id, int price", "int requestId, int value"))
        controller.write_text(controller_original.replace("/prices/calculate", "/costs/estimate")
                              .replace("request.subtotal()", "request.base()"))
        # A third route exercises composition beyond the first GET/POST pair.
        text = controller.read_text()
        start = text.index('    @PostMapping')
        duplicate = text[start:text.rfind("}")].replace("calculate(", "quote(").replace("/costs/estimate", "/costs/quote")
        controller.write_text(text[:text.rfind("}")] + duplicate + "}\n")
        http.run_case(edited, work / "changed", [
            ("/prices/4", 200, {"requestId": 4, "value": 2}),
            post({"id": 7, "base": 10, "fee": 2}, expected={"requestId": 7, "value": 10}, path="/costs/estimate"),
            post({"id": 8, "base": 5, "fee": 1}, expected={"requestId": 8, "value": 4}, path="/costs/quote"),
            post({}, expected={"requestId": 0, "value": -2}, path="/costs/estimate"),
            post({}, 405, "Method Not Allowed"),
        ])

        service.write_text(service_original)
        request.write_text(request_original)
        response.write_text(response_original)
        controller.write_text(controller_original.replace("@RequestBody PriceRequest", "@RequestBody(required = false) PriceRequest"))
        rejected(edited, work / "optional-body", "J2R-E201", "plain record parameter with @RequestBody")
        controller.write_text(controller_original.replace("PostMapping", "PutMapping"))
        rejected(edited, work / "unsupported-mapping", "J2R-E201", "GetMapping")
        controller.write_text(controller_original)
        request.write_text(request_original.replace("int fee", "int fee, boolean note"))
        rejected(edited, work / "unsupported-component", "J2R-E201", "plain int record component")
        request.write_text(request_original)
        start = controller_original.index("    @PostMapping")
        duplicate = controller_original[start:controller_original.rfind("}")].replace("calculate(", "quote(")
        controller.write_text(controller_original[:controller_original.rfind("}")] + duplicate + "}\n")
        rejected(edited, work / "duplicate-route", "J2R-E403", "duplicate HTTP mapping")


if __name__ == "__main__":
    main()
