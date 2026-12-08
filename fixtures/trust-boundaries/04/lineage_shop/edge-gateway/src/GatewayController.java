package gateway;

import jakarta.annotation.security.PermitAll;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class GatewayController {
    @PermitAll
    @GetMapping("/health")
    public String health() {
        return "ok";
    }

    @GetMapping("/api/customers")
    public String proxyCustomers() {
        return "proxy";
    }
}
