export class UserRecord {
  // @DataClassification("pii") comment
  @DataClassification("restricted")
  taxId: string = "SECRET_TAX_ID_888";

  @GdprSensitive
  passportNo: string = "PASS_VALUE_111";
}
