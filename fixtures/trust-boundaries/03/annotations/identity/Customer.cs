namespace Identity;

// [PersonalData] commented out lookalike
public class Customer
{
    private const string Fake = "[PersonalData] inside string";
    private const string ApiSecret = "SUPER_SECRET_TOKEN_999";

    [PersonalData]
    public string Email { get; set; } = "alice@example.com";

    [ProtectedPersonalData]
    public string Ssn { get; set; } = "123-45-6789";
}
