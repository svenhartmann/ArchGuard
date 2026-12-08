package api;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class PublicCustomerController {
    @GetMapping("/customers")
    public String listCustomers() {
        return "ok";
    }
}
