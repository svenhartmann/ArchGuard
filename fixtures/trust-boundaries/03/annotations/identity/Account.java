package identity;

/* @PersonalData inside block comment */
@Table(name = "accounts")
public class Account {
    private static final String NOTE = "@SensitiveData inside string";

    @PersonalData
    private String holderEmail;

    @DataClassification(
        "confidential"
    )
    private String taxNumber = "PRIVATE_TAX_VALUE_777";
}
