resource "azurerm_oracle_autonomous_database" "ora" {
  name = "ora"
}

resource "azurerm_oracle_cloud_vm_cluster" "vm" {
  name = "vm"
}

resource "azurerm_cosmosdb_account" "cosmos" {
  name = "cosmos"
}

resource "azurerm_mssql_managed_instance" "mi" {
  name = "mi"
}

resource "azurerm_mariadb_server" "maria" {
  name = "maria"
}
