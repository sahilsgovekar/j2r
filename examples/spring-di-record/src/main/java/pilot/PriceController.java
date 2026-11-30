package pilot;

import org.springframework.web.bind.annotation.GetMapping;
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
        return new PriceResponse(id, pricing.price(id));
    }
}
