class CreateOrders < ActiveRecord::Migration[7.1]
  def change
    create_table :orders, force: :cascade do |t|
      t.references :customers, foreign_key: true
      t.timestamps
    end
    create_table "invoices" do |t|
      t.string :number
    end
    create_table(
      :wrapped_items,
      id: false
    ) { |t| t.string :sku }
    create_table "sales.reports"
    create_table :shipments,
                 force: true do |t|
    end
    rename_table :old_name, "new_name"
    change_table :accounts do |t|
      t.string :nick
    end
    add_column :ignored, :flag, :boolean
    create_join_table :users, :groups, table_name: :memberships
    execute <<~SQL
      create_table :in_heredoc
    SQL
    note = 'create_table :in_string'
    # create_table :in_comment
  end

  def down
    drop_table :orders
  end

=begin
  create_table :in_block_comment
=end
end
