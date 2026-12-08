package billing;

import org.springframework.security.access.prepost.PreAuthorize;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class BillingController {
    @PreAuthorize("hasRole('ADMIN')")
    @GetMapping("/admin/customers")
    public String listAdmin() {
        return "SELECT id, email FROM customers";
    }

    @GetMapping("/internal/customers")
    public String listInternal() {
        return "SELECT id, email FROM customers";
    }
}
