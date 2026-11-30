class Invoice < ApplicationRecord
  class Config
    VALUE = 1
  end

  self.table_name = "invoices_nested"
end
