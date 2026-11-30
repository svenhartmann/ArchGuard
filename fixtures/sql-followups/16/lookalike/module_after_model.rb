class Invoice < ApplicationRecord
  self.table_name = "invoices_own"
end

module Legacy
  self.table_name = "legacy_not_a_model"
end
