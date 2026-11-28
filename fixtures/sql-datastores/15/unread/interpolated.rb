class Prefixed < ActiveRecord::Migration[7.1]
  def change
    create_table "#{prefix}_orders" do |t|
    end
  end
end
