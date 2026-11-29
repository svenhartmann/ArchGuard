class Broken < ActiveRecord::Migration[7.1]
  def change
    create_table :before_break
    execute <<~SQL
      create_table :never_seen
  end
end
