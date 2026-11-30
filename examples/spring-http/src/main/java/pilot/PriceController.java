package pilot;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class PriceController {
    @GetMapping(value = "/prices/{id}", produces = "application/json")
    public int price(@PathVariable("id") int id) {
        return id + 1;
    }
}
