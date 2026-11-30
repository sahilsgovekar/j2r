package pilot;

import jakarta.validation.Valid;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class PriceController {
    private final Pricing pricing;

    public PriceController(Pricing pricing) {
        this.pricing = pricing;
    }

    @GetMapping(value = "/prices/{id}", produces = "application/json")
    public PriceResponse price(@PathVariable("id") int id) {
        return new PriceResponse(id, pricing.price(id), "price", null);
    }
    @PostMapping(value = "/prices/calculate", consumes = "application/json", produces = "application/json")
    public PriceResponse calculate(@Valid @RequestBody PriceRequest request) {
        return new PriceResponse(request.id(), pricing.price(request.subtotal() + request.fee()), request.name(), request.note());
    }
    @PostMapping(value = "/prices/raw", consumes = "application/json", produces = "application/json")
    public PriceResponse raw(@RequestBody PriceRequest request) {
        return new PriceResponse(request.id(), pricing.price(request.subtotal() + request.fee()), request.name(), request.note());
    }
}
