"""Compare constructor injection and record JSON with the Spring Boot reference."""
import importlib.util
import re
import shutil
import tempfile
from pathlib import Path

spec = importlib.util.spec_from_file_location("spring_http", Path(__file__).with_name("spring-http.py"))
http = importlib.util.module_from_spec(spec)
spec.loader.exec_module(http)

PROJECT = http.ROOT / "examples/spring-di-record"


def rejected(project, output, code, message):
    result = http.build(project, output, capture_output=True, text=True)
    assert result.returncode != 0, "Expected unsupported source to block the build"
    assert re.search(rf"{code} src/main/java/pilot/\w+\.java:\d+:\d+ .*{message}",
                     result.stderr), result.stderr
    assert not (output / "frontend/application.ir.pb").exists()
    assert not (output / "release").exists()
    print(f"PASS rejection {code} ({message})", flush=True)


def main():
    http.BUILD.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=http.BUILD, prefix="spring-di-record-test.") as directory:
        work = Path(directory)
        http.run_case(PROJECT, work / "original", [
            ("/prices/4", 200, {"id": 4, "price": 5}),
            ("/prices/0", 200, {"id": 0, "price": 1}),
            ("/prices/-2147483648", 200, {"id": -2147483648, "price": -2147483647}),
            ("/prices/2147483647", 200, {"id": 2147483647, "price": -2147483648}),
            ("/prices/2147483648", 400, "Bad Request"),
            ("/prices/not-a-number", 400, "Bad Request"),
            ("/prices/%2B7", 200, {"id": 7, "price": 8}),
            ("/prices/0x10", 200, {"id": 16, "price": 17}),
            ("/prices/1%202", 200, {"id": 12, "price": 13}),
            ("/missing", 404, "Not Found"),
            ("/prices/4/", 404, "Not Found"),
        ])

        edited = work / "edited"
        shutil.copytree(PROJECT, edited, ignore=shutil.ignore_patterns("target"))
        sources = edited / "src/main/java/pilot"
        service = sources / "PricingService.java"
        service_original = service.read_text()
        service.write_text(service_original.replace("id + 1", "id - 2"))
        record = sources / "PriceResponse.java"
        record_original = record.read_text()
        record.write_text(record_original.replace("int id, int price", "int value, int requestedId, int offset"))
        controller = sources / "PriceController.java"
        controller_original = controller.read_text()
        controller.write_text(controller_original.replace("/prices/{id}", "/costs/{id}").replace(
            "new PriceResponse(id, pricing.price(id))",
            "new PriceResponse(this.pricing.price(id + 1), id, -2)"))
        http.run_case(edited, work / "mutated", [
            ("/costs/4", 200, {"value": 3, "requestedId": 4, "offset": -2}),
            ("/costs/-2147483648", 200, {"value": 2147483647, "requestedId": -2147483648, "offset": -2}),
            ("/prices/4", 404, "Not Found"),
        ])

        controller.write_text(controller_original)
        record.write_text(record_original)
        service.write_text(service_original.replace("@Service", ""))
        rejected(edited, work / "missing", "J2R-E401", "no @Service bean")
        service.write_text(service_original)
        duplicate = sources / "DiscountService.java"
        duplicate.write_text(service_original.replace("PricingService", "DiscountService"))
        rejected(edited, work / "ambiguous", "J2R-E402", "multiple @Service beans")
        duplicate.unlink()

        # Concrete constructor injection also uses the normal Spring reference path.
        (sources / "Pricing.java").unlink()
        service.write_text(service_original.replace(" implements Pricing", "").replace("@Override", ""))
        controller.write_text(controller_original.replace("Pricing pricing", "PricingService pricing"))
        http.run_case(edited, work / "concrete", [
            ("/prices/4", 200, {"id": 4, "price": 5}),
        ])

        record.write_text(record_original.replace("{}", "{ public int price() { return 0; } }"))
        rejected(edited, work / "record-accessor", "J2R-E201", "plain int components")
        record.write_text(record_original)
        controller.write_text(controller.read_text().replace(
            "this.pricing = pricing;", "this.pricing = new PricingService();"))
        rejected(edited, work / "manual-construction", "J2R-E201", "constructorParameter")


if __name__ == "__main__":
    main()
