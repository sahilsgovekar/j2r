"""Compare nullable UTF-16 String DTOs and validation with Spring Boot."""
import importlib.util
import json
import re
import shutil
import tempfile
from pathlib import Path

spec = importlib.util.spec_from_file_location("spring_http", Path(__file__).with_name("spring-http.py"))
http = importlib.util.module_from_spec(spec)
spec.loader.exec_module(http)
PROJECT = http.ROOT / "examples/spring-string-dto"


def response(name, note=None, identifier=1, price=1):
    return {"id": identifier, "price": price, "name": name, "note": note}


def post(body, expected, status=200, path="/prices/calculate"):
    if not isinstance(body, str):
        body = json.dumps(body)
    return "POST", path, body, "application/json", status, expected


def rejected(project, output, code, message):
    result = http.build(project, output, capture_output=True, text=True)
    assert result.returncode != 0, "Expected unsupported String syntax to block the build"
    assert re.search(rf"{code} src/main/java/pilot/\w+\.java:\d+:\d+ .*{message}", result.stderr), result.stderr
    assert not (output / "frontend/application.ir.pb").exists()
    assert not (output / "release").exists()
    print(f"PASS rejection {code} ({message})", flush=True)


def main():
    http.BUILD.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=http.BUILD, prefix="spring-string-dto-test.") as directory:
        work = Path(directory)
        http.run_case(PROJECT, work / "original", [
            ("/prices/4", 200, response("price", identifier=4, price=5)),
            post({"id":4,"subtotal":10,"fee":2,"name":"Ada","note":"hello"}, response("Ada","hello",4,13)),
            post({"id":1,"name":"Ada"}, response("Ada")),
            post({"id":1,"name":"Ada","note":None}, response("Ada")),
            post({"id":1,"name":"Ada","note":""}, response("Ada","")),
            post({"id":1,"name":"Ada","note":"null"}, response("Ada","null")),
            *[post({"id":1,"name":name}, "Bad Request", 400) for name in [
                None, "", " ", "\t\r\n", "\u0000\u001f ", "x"*13, "😀"*7,
            ]],
            post({"id":1}, "Bad Request", 400),
            post({"id":1,"name":"\u2003"}, response("\u2003")),
            post({"id":1,"name":"\u00a0"}, response("\u00a0")),
            post({"id":1,"name":"\u200b"}, response("\u200b")),
            post({"id":1,"name":"😀"*6}, response("😀"*6)),
            post(json.dumps({"id":1,"name":"Café 🌍"}, ensure_ascii=False), response("Café 🌍")),
            post({"id":1,"name":"e\u0301"}, response("e\u0301")),
            post({"id":1,"name":"Ada","note":"😀"*10}, response("Ada","😀"*10)),
            post({"id":1,"name":"Ada","note":"😀"*11}, "Bad Request", 400),
            post({"id":1,"name":"Ada","note":'quote" slash\\ tab\t line\n'}, "Bad Request", 400),
            post({"id":1,"name":"a\tb\nc\"d"}, response('a\tb\nc"d')),
            post({"id":1,"name":"Ada","note":"\\/\b\f\r\n\t"}, response("Ada","\\/\b\f\r\n\t")),
            post({"id":1,"name":"\ud800"}, response("\ud800")),
            post({"id":1,"name":"\udc00"}, response("\udc00")),
            post({"id":1,"name":"a\ud800b"}, response("a\ud800b")),
            post({"id":1,"name":123,"note":False}, response("123","false")),
            post({"id":1,"name":True,"note":42}, response("true","42")),
            post('{"id":1,"name":1e+03,"note":2.50}', response("1e+03","2.50")),
            post('{"id":1,"name":-0}', response("-0")),
            post({"id":1,"name":[]}, "Bad Request", 400),
            post({"id":1,"name":{}}, "Bad Request", 400),
            post({"id":1,"name":"Ada","note":[]}, "Bad Request", 400),
            post('{"id":1,"name":{},"name":"Ada"}', "Bad Request", 400),
            post('{"id":1,"name":"","name":"Ada"}', response("Ada")),
            post('{"id":1,"name":"Ada","name":""}', "Bad Request", 400),
            post({}, response(None, identifier=0), path="/prices/raw"),
            post({"name":None}, response(None, identifier=0), path="/prices/raw"),
            post({"name":"   "}, response("   ", identifier=0), path="/prices/raw"),
            post('{"name":1000000000000000000000000000000}', response("1000000000000000000000000000000", identifier=0), path="/prices/raw"),
            post({"id":1,"name":"Ada","extra":{"ignored":"🌍"}}, response("Ada")),
            post('{"id":1,"name":', "Bad Request", 400),
        ])

        edited = work / "edited"
        shutil.copytree(PROJECT, edited, ignore=shutil.ignore_patterns("target"))
        sources = edited / "src/main/java/pilot"
        request = sources / "PriceRequest.java"
        request_original = request.read_text()
        controller = sources / "PriceController.java"
        controller_original = controller.read_text()
        record = sources / "PriceResponse.java"
        record_original = record.read_text()
        service = sources / "PricingService.java"
        service_original = service.read_text()

        request.write_text("""package pilot;
import jakarta.validation.constraints.NotBlank;
import jakarta.validation.constraints.Size;
public record PriceRequest(
    @Size(min=2, max=2) String note,
    @NotBlank @Size(max=3) String label,
    int id, int fee, int subtotal
) {}
""")
        record.write_text("package pilot; public record PriceResponse(String note, String displayName, int id, int price, String marker) {}\n")
        service.write_text(service_original.replace("id + 1", "id - 2"))
        # The source literal contains an unpaired UTF-16 surrogate.
        controller.write_text(controller_original.replace(
            'new PriceResponse(id, pricing.price(id), "price", null)',
            'new PriceResponse(null, "price", id, pricing.price(id), "\\uD800")').replace(
            'new PriceResponse(request.id(), pricing.price(request.subtotal() + request.fee()), request.name(), request.note())',
            'new PriceResponse(request.note(), request.label(), request.id(), pricing.price(request.subtotal() + request.fee()), "\\uD800")'))
        def changed(label, note):
            return {"note":note,"displayName":label,"id":1,"price":-2,"marker":"\ud800"}
        http.run_case(edited, work / "changed", [
            post({"id":1,"label":"A"}, changed("A",None)),
            post({"id":1,"label":"😀","note":"😀"}, changed("😀","😀")),
            post({"id":1,"label":"A","note":"e\u0301"}, changed("A","e\u0301")),
            post({"id":1,"label":"A","note":"a"}, "Bad Request", 400),
            post({"id":1,"label":"😀😀"}, "Bad Request", 400),
            post({"id":1,"label":"ABCD"}, "Bad Request", 400),
        ])

        request.write_text(request_original.replace("@Size(max = 20)", "@Size(min = 3, max = 2)"))
        record.write_text(record_original)
        controller.write_text(controller_original)
        service.write_text(service_original)
        rejected(edited, work / "bad-size", "J2R-E404", "Size requires")
        request.write_text(request_original.replace("@Size(max = 20)", "@Size(min = -1)"))
        rejected(edited, work / "negative-size", "J2R-E404", "Size requires")
        request.write_text(request_original.replace("@Size(max = 20)", '@Size(max = 20, message = "too long")'))
        rejected(edited, work / "size-message", "J2R-E404", "default attributes")
        request.write_text(request_original.replace("@NotBlank", "@Min(0)"))
        rejected(edited, work / "wrong-constraint-type", "J2R-E404", "unsupported String constraint")
        request.write_text(request_original)
        controller.write_text(controller_original.replace("request.name()", "request.name().trim()"))
        rejected(edited, work / "unsupported-string-method", "J2R-E201", "request String accessor")
        controller.write_text(controller_original.replace("request.name()", 'request.name() + "!"'))
        rejected(edited, work / "unsupported-concatenation", "J2R-E201", "request String accessor")

        # Nullable String DTOs work on the original web graph without validation.
        controller.write_text(controller_original.replace("@Valid ", "").replace("import jakarta.validation.Valid;\n", ""))
        request.write_text("package pilot; public record PriceRequest(int id, int subtotal, int fee, String name, String note) {}\n")
        shutil.copyfile(http.ROOT / "examples/spring-json-routes/pom.xml", edited / "pom.xml")
        shutil.copyfile(http.ROOT / "examples/spring-json-routes/j2r-maven.lock", edited / "j2r-maven.lock")
        http.run_case(edited, work / "web-only", [
            post({}, response(None, identifier=0)),
            post({"id":1,"name":True}, response("true")),
        ])


if __name__ == "__main__":
    main()
