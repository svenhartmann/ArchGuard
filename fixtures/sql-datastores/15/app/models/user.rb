class User < ApplicationRecord
  self.table_name = "app_users"
end

class Admin < User
  self.table_name =
    :admins
end

class Guest < ActiveRecord::Base
  self.table_name = "auth.guests"
end

class Plain < ApplicationRecord
end
