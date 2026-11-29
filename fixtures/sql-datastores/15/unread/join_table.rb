class Join < ActiveRecord::Migration[7.1]
  def change
    create_join_table :users, :groups
  end
end
