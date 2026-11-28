Sequel.migration do
  change do
    create_table(:sequel_orders) { primary_key :id }
  end
end
