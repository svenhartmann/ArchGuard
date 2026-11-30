class Mixed < ApplicationRecord
	class Inner
  end
  self.table_name = "mixed_x"
end
