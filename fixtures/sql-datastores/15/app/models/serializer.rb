# Not an ActiveRecord model: a plain class.

class OrderSerializer
  def self.table_name
    "a_method_not_a_model"
  end

  self.table_name = "not_a_model"
end

table_name = "local_variable"
