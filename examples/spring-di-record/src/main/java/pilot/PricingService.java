package pilot;

import org.springframework.stereotype.Service;

@Service
public class PricingService implements Pricing {
    @Override
    public int price(int id) {
        return id + 1;
    }
}
