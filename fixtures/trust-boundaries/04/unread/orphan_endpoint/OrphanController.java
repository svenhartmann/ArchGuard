package orphan;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class OrphanController {
    @GetMapping("/orphan")
    public String orphan() {
        return "none";
    }
}
