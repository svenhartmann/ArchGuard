class Audits < ActiveRecord::Migration[7.1]
  def change
    safety_assured { create_table :audits }
  end
end
