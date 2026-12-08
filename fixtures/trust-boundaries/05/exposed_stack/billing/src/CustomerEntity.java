package billing;

@Table(name = "customers")
public class CustomerEntity {
    @PersonalData
    private String email = "SECRET_CARD_4242";
}
