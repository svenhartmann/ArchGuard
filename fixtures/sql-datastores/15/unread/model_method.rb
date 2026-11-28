class Computed < ApplicationRecord
  def self.table_name
    "computed_#{Time.now.year}"
  end
end
